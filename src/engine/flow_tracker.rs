use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, RwLock};

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6TABLE_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
    MIB_UDP6TABLE_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};

pub const PROTO_TCP: u8 = 6;
pub const PROTO_UDP: u8 = 17;

/// Packed socket key: [proto:8][local_port:16][remote_port:16].
#[inline]
pub fn flow_key(proto: u8, local_port: u16, remote_port: u16) -> u64 {
    ((proto as u64) << 32) | ((local_port as u64) << 16) | (remote_port as u64)
}

#[derive(Clone, Debug)]
pub struct TargetFilter {
    /// Lowercase full executable paths
    pub exact_paths: HashSet<String>,
    /// Lowercase executable file names (e.g., "discord.exe") as update-resilient fallback
    pub exe_names: HashSet<String>,
}

impl TargetFilter {
    pub fn empty() -> Self {
        Self {
            exact_paths: HashSet::new(),
            exe_names: HashSet::new(),
        }
    }

    pub fn from_paths(paths: &[String]) -> Self {
        let mut exact_paths = HashSet::with_capacity(paths.len());
        let mut exe_names = HashSet::with_capacity(paths.len());
        for p in paths {
            let norm = normalize_path(p);
            if !norm.is_empty() {
                if let Some(name) = extract_exe_name(&norm) {
                    exe_names.insert(name.to_string());
                }
                exact_paths.insert(norm);
            }
        }
        Self {
            exact_paths,
            exe_names,
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.exact_paths.is_empty() && self.exe_names.is_empty()
    }

    #[inline]
    pub fn matches_path(&self, lower_path: &str) -> bool {
        if self.exact_paths.contains(lower_path) {
            return true;
        }
        if let Some(name) = extract_exe_name(lower_path) {
            return self.exe_names.contains(name);
        }
        false
    }
}

struct TrackerInner {
    targets: TargetFilter,
    /// flow_key -> pid
    flows: HashMap<u64, u32>,
    /// pid -> (lower_exe_path, cached_is_target)
    pid_cache: HashMap<u32, (String, bool)>,
}

#[derive(Clone)]
pub struct FlowTracker {
    global_mode: Arc<AtomicBool>,
    /// Temporary local TCP port owned by SoloDPI's own 1-click reachability test.
    test_local_port: Arc<AtomicU16>,
    inner: Arc<RwLock<TrackerInner>>,
}

impl FlowTracker {
    pub fn new() -> Self {
        Self {
            global_mode: Arc::new(AtomicBool::new(false)),
            test_local_port: Arc::new(AtomicU16::new(0)),
            inner: Arc::new(RwLock::new(TrackerInner {
                targets: TargetFilter::empty(),
                flows: HashMap::with_capacity(1024),
                pid_cache: HashMap::with_capacity(256),
            })),
        }
    }

    pub fn set_test_local_port(&self, port: u16) {
        self.test_local_port.store(port, Ordering::Release);
    }

    pub fn set_global_mode(&self, enabled: bool) {
        self.global_mode.store(enabled, Ordering::Release);
    }

    #[inline]
    pub fn is_global_mode(&self) -> bool {
        self.global_mode.load(Ordering::Acquire)
    }

    /// Updates target applications and immediately re-evaluates cached PIDs + active sockets.
    pub fn set_targets(&self, paths: &[String]) {
        let new_filter = TargetFilter::from_paths(paths);
        if let Ok(mut guard) = self.inner.write() {
            guard.targets = new_filter;
            let targets_clone = guard.targets.clone();
            for (_pid, (path, is_target)) in guard.pid_cache.iter_mut() {
                *is_target = targets_clone.matches_path(path);
            }
        }
        self.seed_from_system_tables(true);
    }

    pub fn has_targets(&self) -> bool {
        if self.is_global_mode() {
            return true;
        }
        self.inner
            .read()
            .map(|g| !g.targets.is_empty())
            .unwrap_or(false)
    }

    /// Called by the WINDIVERT_LAYER_FLOW background thread on FLOW_ESTABLISHED.
    pub fn on_flow_established(&self, proto: u8, local_port: u16, remote_port: u16, pid: u32) {
        if pid == 0 || local_port == 0 {
            return;
        }
        let key = flow_key(proto, local_port, remote_port);
        let wildcard_key = flow_key(proto, local_port, 0);

        // Pre-resolve PID path outside write lock if unknown
        let needs_resolve = self
            .inner
            .read()
            .map(|g| !g.pid_cache.contains_key(&pid))
            .unwrap_or(false);
        let resolved_path = if needs_resolve {
            query_process_image_lower(pid)
        } else {
            None
        };

        if let Ok(mut guard) = self.inner.write() {
            if guard.flows.len() > 16_384 {
                guard.flows.clear();
            }
            guard.flows.insert(key, pid);
            if proto == PROTO_UDP {
                guard.flows.insert(wildcard_key, pid);
            }
            if let Some(path) = resolved_path {
                let is_target = guard.targets.matches_path(&path);
                if guard.pid_cache.len() > 4096 {
                    guard.pid_cache.clear();
                }
                guard.pid_cache.insert(pid, (path, is_target));
            }
        }
    }

    /// Called by the WINDIVERT_LAYER_FLOW background thread on FLOW_DELETED.
    pub fn on_flow_deleted(&self, proto: u8, local_port: u16, remote_port: u16) {
        let key = flow_key(proto, local_port, remote_port);
        if let Ok(mut guard) = self.inner.write() {
            guard.flows.remove(&key);
        }
    }

    /// Hot-path check used by WINDIVERT_LAYER_NETWORK for every intercepted outbound handshake.
    /// Returns `Some(matched_exe_key)` if targeted (or `"__global__"` in Global mode),
    /// allowing both strict per-app routing and real per-app live traffic pulse tracking.
    pub fn match_target_flow(&self, proto: u8, local_port: u16, remote_port: u16) -> Option<String> {
        if self.is_global_mode() {
            return Some("__global__".to_string());
        }
        if proto == PROTO_TCP && remote_port == 443 {
            let tp = self.test_local_port.load(Ordering::Acquire);
            if tp != 0 && tp == local_port {
                return Some("__test__".to_string());
            }
        }
        let exact = flow_key(proto, local_port, remote_port);
        let wildcard = flow_key(proto, local_port, 0);

        // Fast read-lock path
        let lookup = {
            let guard = match self.inner.read() {
                Ok(g) => g,
                Err(_) => return None,
            };
            if guard.targets.is_empty() {
                return None;
            }
            if let Some(&pid) = guard.flows.get(&exact).or_else(|| {
                if proto == PROTO_UDP {
                    guard.flows.get(&wildcard)
                } else {
                    None
                }
            }) {
                if let Some((path, is_target)) = guard.pid_cache.get(&pid) {
                    return if *is_target { Some(path.clone()) } else { None };
                }
                Some(pid)
            } else {
                None
            }
        };

        if let Some(pid) = lookup {
            return self.resolve_and_cache_pid(pid);
        }

        // Cache miss: refresh the matching protocol table immediately.
        if proto == PROTO_TCP {
            self.refresh_tcp_tables();
        } else {
            self.refresh_udp_tables();
        }

        let retry_pid = {
            let guard = match self.inner.read() {
                Ok(g) => g,
                Err(_) => return None,
            };
            guard
                .flows
                .get(&exact)
                .or_else(|| {
                    if proto == PROTO_UDP {
                        guard.flows.get(&wildcard)
                    } else {
                        None
                    }
                })
                .copied()
        };

        if let Some(pid) = retry_pid {
            return self.resolve_and_cache_pid(pid);
        }
        None
    }

    #[cfg(test)]
    #[inline]
    pub fn is_target_flow(&self, proto: u8, local_port: u16, remote_port: u16) -> bool {
        self.match_target_flow(proto, local_port, remote_port)
            .is_some()
    }

    fn resolve_and_cache_pid(&self, pid: u32) -> Option<String> {
        let path = query_process_image_lower(pid).unwrap_or_default();
        if let Ok(mut guard) = self.inner.write() {
            let is_target = !path.is_empty() && guard.targets.matches_path(&path);
            if guard.pid_cache.len() > 4096 {
                guard.pid_cache.clear();
            }
            let matched = if is_target { Some(path.clone()) } else { None };
            guard.pid_cache.insert(pid, (path, is_target));
            return matched;
        }
        None
    }

    /// Snapshots Windows active IPv4/IPv6 TCP and UDP tables with owning PIDs.
    pub fn seed_from_system_tables(&self, _force: bool) {
        let mut entries: Vec<(u64, u32)> = Vec::with_capacity(256);
        collect_tcp_v4(&mut entries);
        collect_tcp_v6(&mut entries);
        collect_udp_v4(&mut entries);
        collect_udp_v6(&mut entries);
        self.merge_table_entries(entries);
    }

    fn refresh_tcp_tables(&self) {
        let mut entries: Vec<(u64, u32)> = Vec::with_capacity(192);
        collect_tcp_v4(&mut entries);
        collect_tcp_v6(&mut entries);
        self.merge_table_entries(entries);
    }

    fn refresh_udp_tables(&self) {
        let mut entries: Vec<(u64, u32)> = Vec::with_capacity(128);
        collect_udp_v4(&mut entries);
        collect_udp_v6(&mut entries);
        self.merge_table_entries(entries);
    }

    fn merge_table_entries(&self, entries: Vec<(u64, u32)>) {
        if let Ok(mut guard) = self.inner.write() {
            if guard.flows.len() > 16_384 {
                guard.flows.clear();
            }
            for (k, pid) in entries {
                if pid != 0 {
                    guard.flows.insert(k, pid);
                }
            }
        }
    }
}

pub fn normalize_path(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

pub fn extract_exe_name(lower_path: &str) -> Option<&str> {
    lower_path.rsplit('\\').next().filter(|s| !s.is_empty())
}

pub fn query_process_image_lower(pid: u32) -> Option<String> {
    query_process_image_exact(pid).map(|s| normalize_path(&s))
}

pub fn query_process_image_exact(pid: u32) -> Option<String> {
    if pid == 0 || pid == 4 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok != 0 && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

fn collect_tcp_v4(out: &mut Vec<(u64, u32)>) {
    unsafe {
        let mut size = 0u32;
        GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
        if size == 0 {
            return;
        }
        let mut buf = vec![0u8; size as usize + 1024];
        let mut buf_size = buf.len() as u32;
        if GetExtendedTcpTable(
            buf.as_mut_ptr() as *mut _,
            &mut buf_size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        ) == 0
        {
            let table = &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID);
            let count = table.dwNumEntries as usize;
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
            for row in rows {
                let local_port = u16::from_be(row.dwLocalPort as u16);
                let remote_port = u16::from_be(row.dwRemotePort as u16);
                if local_port != 0 && remote_port != 0 && row.dwOwningPid != 0 {
                    out.push((
                        flow_key(PROTO_TCP, local_port, remote_port),
                        row.dwOwningPid,
                    ));
                }
            }
        }
    }
}

fn collect_tcp_v6(out: &mut Vec<(u64, u32)>) {
    unsafe {
        let mut size = 0u32;
        GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            AF_INET6 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
        if size == 0 {
            return;
        }
        let mut buf = vec![0u8; size as usize + 1024];
        let mut buf_size = buf.len() as u32;
        if GetExtendedTcpTable(
            buf.as_mut_ptr() as *mut _,
            &mut buf_size,
            0,
            AF_INET6 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        ) == 0
        {
            let table = &*(buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID);
            let count = table.dwNumEntries as usize;
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
            for row in rows {
                let local_port = u16::from_be(row.dwLocalPort as u16);
                let remote_port = u16::from_be(row.dwRemotePort as u16);
                if local_port != 0 && remote_port != 0 && row.dwOwningPid != 0 {
                    out.push((
                        flow_key(PROTO_TCP, local_port, remote_port),
                        row.dwOwningPid,
                    ));
                }
            }
        }
    }
}

fn collect_udp_v4(out: &mut Vec<(u64, u32)>) {
    unsafe {
        let mut size = 0u32;
        GetExtendedUdpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            AF_INET as u32,
            UDP_TABLE_OWNER_PID,
            0,
        );
        if size == 0 {
            return;
        }
        let mut buf = vec![0u8; size as usize + 1024];
        let mut buf_size = buf.len() as u32;
        if GetExtendedUdpTable(
            buf.as_mut_ptr() as *mut _,
            &mut buf_size,
            0,
            AF_INET as u32,
            UDP_TABLE_OWNER_PID,
            0,
        ) == 0
        {
            let table = &*(buf.as_ptr() as *const MIB_UDPTABLE_OWNER_PID);
            let count = table.dwNumEntries as usize;
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
            for row in rows {
                let local_port = u16::from_be(row.dwLocalPort as u16);
                if local_port != 0 && row.dwOwningPid != 0 {
                    out.push((flow_key(PROTO_UDP, local_port, 0), row.dwOwningPid));
                }
            }
        }
    }
}

fn collect_udp_v6(out: &mut Vec<(u64, u32)>) {
    unsafe {
        let mut size = 0u32;
        GetExtendedUdpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            AF_INET6 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        );
        if size == 0 {
            return;
        }
        let mut buf = vec![0u8; size as usize + 1024];
        let mut buf_size = buf.len() as u32;
        if GetExtendedUdpTable(
            buf.as_mut_ptr() as *mut _,
            &mut buf_size,
            0,
            AF_INET6 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        ) == 0
        {
            let table = &*(buf.as_ptr() as *const MIB_UDP6TABLE_OWNER_PID);
            let count = table.dwNumEntries as usize;
            let rows = std::slice::from_raw_parts(table.table.as_ptr(), count);
            for row in rows {
                let local_port = u16::from_be(row.dwLocalPort as u16);
                if local_port != 0 && row.dwOwningPid != 0 {
                    out.push((flow_key(PROTO_UDP, local_port, 0), row.dwOwningPid));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_mode_switches_cleanly_to_per_app_mode() {
        let tracker = FlowTracker::new();
        assert!(!tracker.has_targets());
        assert!(!tracker.is_target_flow(PROTO_TCP, 51234, 443));

        // Enable Komple Acik (Global Mode)
        tracker.set_global_mode(true);
        assert!(tracker.has_targets());
        assert!(tracker.is_target_flow(PROTO_TCP, 51234, 443));
        assert!(tracker.is_target_flow(PROTO_TCP, 60000, 80));

        // Turn Global Mode OFF -> returns cleanly to strict per-app filtering
        tracker.set_global_mode(false);
        assert!(!tracker.has_targets());
        assert!(!tracker.is_target_flow(PROTO_TCP, 51234, 443));
    }
}
