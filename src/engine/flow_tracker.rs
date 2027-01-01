use std::collections::HashMap;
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
pub const MAX_TRACKED_PULSE_SLOTS: usize = 64;

/// Packed socket key: [proto:8][local_port:16][remote_port:16].
#[inline]
pub fn flow_key(proto: u8, local_port: u16, remote_port: u16) -> u64 {
    ((proto as u64) << 32) | ((local_port as u64) << 16) | (remote_port as u64)
}

/// Zero-allocation result returned on the packet hot path.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FlowMatch {
    Global,
    Test,
    App(u16),
}

#[derive(Clone, Debug)]
struct TargetEntry {
    exact_path: String,
    exe_name: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct TargetFilter {
    entries: Vec<TargetEntry>,
}

impl TargetFilter {
    pub fn empty() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn from_paths(paths: &[String]) -> Self {
        let mut entries = Vec::with_capacity(paths.len());
        for p in paths {
            let norm = normalize_path(p);
            if !norm.is_empty() && !entries.iter().any(|e: &TargetEntry| e.exact_path == norm) {
                let exe_name = extract_exe_name(&norm).map(|s| s.to_string());
                entries.push(TargetEntry {
                    exact_path: norm,
                    exe_name,
                });
            }
        }
        Self { entries }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns the compact target slot index (`0..MAX_TRACKED_PULSE_SLOTS`) when `lower_path` matches.
    #[inline]
    pub fn match_index(&self, lower_path: &str) -> Option<u16> {
        let name = extract_exe_name(lower_path);
        for (i, entry) in self.entries.iter().enumerate() {
            if entry.exact_path == lower_path {
                return Some((i.min(MAX_TRACKED_PULSE_SLOTS - 1)) as u16);
            }
            if let (Some(n), Some(en)) = (name, entry.exe_name.as_deref())
                && n == en
            {
                return Some((i.min(MAX_TRACKED_PULSE_SLOTS - 1)) as u16);
            }
        }
        None
    }
}

struct TrackerInner {
    targets: TargetFilter,
    /// flow_key -> pid (scoped to outbound port 443/80/QUIC flows)
    flows: HashMap<u64, u32>,
    /// pid -> Option<target_slot_idx> (ZERO heap Strings cached!)
    pid_cache: HashMap<u32, Option<u16>>,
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
                flows: HashMap::new(),
                pid_cache: HashMap::new(),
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

    /// Updates target applications and clears cached PID verdicts so they re-evaluate lazily.
    pub fn set_targets(&self, paths: &[String]) {
        let new_filter = TargetFilter::from_paths(paths);
        let has_any = !new_filter.is_empty();
        if let Ok(mut guard) = self.inner.write() {
            guard.targets = new_filter;
            guard.pid_cache.clear();
            if !has_any {
                guard.flows.clear();
                guard.flows.shrink_to_fit();
                guard.pid_cache.shrink_to_fit();
            }
        }
        if has_any && !self.is_global_mode() {
            self.seed_from_system_tables();
        }
    }

    /// Releases runtime flow/PID caches when DPI stops or runs in Global mode.
    pub fn clear_runtime_caches(&self) {
        if let Ok(mut guard) = self.inner.write() {
            guard.flows.clear();
            guard.flows.shrink_to_fit();
            guard.pid_cache.clear();
            guard.pid_cache.shrink_to_fit();
        }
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

    pub fn target_index_for(&self, lower_path: &str) -> Option<u16> {
        self.inner
            .read()
            .ok()
            .and_then(|g| g.targets.match_index(lower_path))
    }

    /// Called by the WINDIVERT_LAYER_FLOW background thread on FLOW_ESTABLISHED.
    pub fn on_flow_established(&self, proto: u8, local_port: u16, remote_port: u16, pid: u32) {
        if pid == 0 || local_port == 0 {
            return;
        }
        let key = flow_key(proto, local_port, remote_port);
        let wildcard_key = flow_key(proto, local_port, 0);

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
            if guard.flows.len() > 4096 {
                guard.flows.clear();
            }
            guard.flows.insert(key, pid);
            if proto == PROTO_UDP {
                guard.flows.insert(wildcard_key, pid);
            }
            if needs_resolve {
                let verdict = resolved_path
                    .as_deref()
                    .and_then(|p| guard.targets.match_index(p));
                if guard.pid_cache.len() > 1024 {
                    guard.pid_cache.clear();
                }
                guard.pid_cache.insert(pid, verdict);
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
    /// Zero heap allocations on cache hit.
    pub fn match_target_flow(&self, proto: u8, local_port: u16, remote_port: u16) -> Option<FlowMatch> {
        if self.is_global_mode() {
            return Some(FlowMatch::Global);
        }
        if proto == PROTO_TCP && remote_port == 443 {
            let tp = self.test_local_port.load(Ordering::Acquire);
            if tp != 0 && tp == local_port {
                return Some(FlowMatch::Test);
            }
        }
        let exact = flow_key(proto, local_port, remote_port);
        let wildcard = flow_key(proto, local_port, 0);

        let lookup_pid = {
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
                if let Some(&verdict) = guard.pid_cache.get(&pid) {
                    return verdict.map(FlowMatch::App);
                }
                Some(pid)
            } else {
                None
            }
        };

        if let Some(pid) = lookup_pid {
            return self.resolve_and_cache_pid(pid).map(FlowMatch::App);
        }

        // Cache miss: refresh only the matching protocol's active sockets for port 443/80.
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
            return self.resolve_and_cache_pid(pid).map(FlowMatch::App);
        }
        None
    }

    #[cfg(test)]
    #[inline]
    pub fn is_target_flow(&self, proto: u8, local_port: u16, remote_port: u16) -> bool {
        self.match_target_flow(proto, local_port, remote_port)
            .is_some()
    }

    fn resolve_and_cache_pid(&self, pid: u32) -> Option<u16> {
        let path = query_process_image_lower(pid);
        if let Ok(mut guard) = self.inner.write() {
            let verdict = path.as_deref().and_then(|p| guard.targets.match_index(p));
            if guard.pid_cache.len() > 1024 {
                guard.pid_cache.clear();
            }
            guard.pid_cache.insert(pid, verdict);
            return verdict;
        }
        None
    }

    /// Snapshots Windows active IPv4/IPv6 TCP (443/80) and UDP tables with owning PIDs.
    pub fn seed_from_system_tables(&self) {
        let mut entries: Vec<(u64, u32)> = Vec::with_capacity(64);
        collect_tcp_v4(&mut entries);
        collect_tcp_v6(&mut entries);
        collect_udp_v4(&mut entries);
        collect_udp_v6(&mut entries);
        self.merge_table_entries(entries);
    }

    fn refresh_tcp_tables(&self) {
        let mut entries: Vec<(u64, u32)> = Vec::with_capacity(64);
        collect_tcp_v4(&mut entries);
        collect_tcp_v6(&mut entries);
        self.merge_table_entries(entries);
    }

    fn refresh_udp_tables(&self) {
        let mut entries: Vec<(u64, u32)> = Vec::with_capacity(48);
        collect_udp_v4(&mut entries);
        collect_udp_v6(&mut entries);
        self.merge_table_entries(entries);
    }

    fn merge_table_entries(&self, entries: Vec<(u64, u32)>) {
        if let Ok(mut guard) = self.inner.write() {
            if guard.flows.len() > 4096 {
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
        let mut buf = vec![0u8; size as usize + 512];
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
                if local_port != 0
                    && (remote_port == 443 || remote_port == 80)
                    && row.dwOwningPid != 0
                {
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
        let mut buf = vec![0u8; size as usize + 512];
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
                if local_port != 0
                    && (remote_port == 443 || remote_port == 80)
                    && row.dwOwningPid != 0
                {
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
        let mut buf = vec![0u8; size as usize + 512];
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
        let mut buf = vec![0u8; size as usize + 512];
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

        // Enable global mode
        tracker.set_global_mode(true);
        assert!(tracker.has_targets());
        assert!(tracker.is_target_flow(PROTO_TCP, 51234, 443));
        assert!(tracker.is_target_flow(PROTO_TCP, 60000, 80));

        // Disable global mode -> back to per-app filtering
        tracker.set_global_mode(false);
        assert!(!tracker.has_targets());
        assert!(!tracker.is_target_flow(PROTO_TCP, 51234, 443));
    }
}
