use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, ToSocketAddrs, UdpSocket};
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{FreeLibrary, HANDLE, HWND};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::config::DpiProfile;
use crate::engine::flow_tracker::{
    FlowMatch, FlowTracker, MAX_TRACKED_PULSE_SLOTS, PROTO_TCP, PROTO_UDP,
};
use crate::engine::windivert::{
    WINDIVERT_EVENT_FLOW_DELETED, WINDIVERT_EVENT_FLOW_ESTABLISHED, WINDIVERT_FLAG_RECV_ONLY,
    WINDIVERT_FLAG_SNIFF, WINDIVERT_LAYER_FLOW, WINDIVERT_LAYER_NETWORK,
    WINDIVERT_PARAM_QUEUE_LENGTH, WINDIVERT_PARAM_QUEUE_SIZE, WINDIVERT_PARAM_QUEUE_TIME,
    WinDivertAddress, WinDivertApi,
};
use crate::logger::AppLogger;

pub const FAKE_TTL_DEFAULT: u8 = 5;
pub const FAKE_TTL_SUPERONLINE: u8 = 3;
pub const FRAG_SIZE: usize = 2;
pub const WRONG_SEQ_OFFSET: u32 = 10_000;
pub const WRONG_ACK_OFFSET: u32 = 66_000;

pub const DNS_V4_ADDR: [u8; 4] = [77, 88, 8, 8];
pub const DNS_V4_PORT: u16 = 1253;
pub const DNS_V6_ADDR: [u8; 16] = [
    0x2a, 0x02, 0x06, 0xb8, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xfe, 0xed, 0x00, 0xff,
];
pub const DNS_V6_PORT: u16 = 1253;

const MAX_PACKET_BUF: usize = 8192;
const WORKER_STACK_BYTES: usize = 128 * 1024;
const FAKE_HTTP_PAYLOAD: &[u8] =
    b"GET / HTTP/1.1\r\nHost: www.w3.org\r\nUser-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64)\r\nAccept: */*\r\nConnection: close\r\n\r\n";

pub struct EngineStats {
    pub dpi_bypassed: AtomicU64,
    pub dns_redirected: AtomicU64,
    pub quic_dropped: AtomicU64,
    pub passthrough: AtomicU64,
    epoch: Instant,
    global_last_pulse_ms: AtomicU64,
    app_pulse_ms: [AtomicU64; MAX_TRACKED_PULSE_SLOTS],
    notify_hwnd: AtomicUsize,
    notify_msg: AtomicU32,
    ui_visible: AtomicBool,
    ui_status_tab: AtomicBool,
    last_notify_ms: AtomicU64,
}

impl Default for EngineStats {
    fn default() -> Self {
        Self {
            dpi_bypassed: AtomicU64::new(0),
            dns_redirected: AtomicU64::new(0),
            quic_dropped: AtomicU64::new(0),
            passthrough: AtomicU64::new(0),
            epoch: Instant::now(),
            global_last_pulse_ms: AtomicU64::new(0),
            app_pulse_ms: std::array::from_fn(|_| AtomicU64::new(0)),
            notify_hwnd: AtomicUsize::new(0),
            notify_msg: AtomicU32::new(0),
            ui_visible: AtomicBool::new(false),
            ui_status_tab: AtomicBool::new(false),
            last_notify_ms: AtomicU64::new(0),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct StatsSnapshot {
    pub dpi_bypassed: u64,
    pub dns_redirected: u64,
    pub quic_dropped: u64,
    pub passthrough: u64,
}

impl EngineStats {
    #[inline]
    fn now_ms(&self) -> u64 {
        (self.epoch.elapsed().as_millis() as u64).saturating_add(1)
    }

    pub fn set_ui_notify_target(&self, hwnd: HWND, msg: u32) {
        self.notify_hwnd.store(hwnd as usize, Ordering::Release);
        self.notify_msg.store(msg, Ordering::Release);
    }

    pub fn set_ui_state(&self, visible: bool, status_tab: bool) {
        self.ui_visible.store(visible, Ordering::Release);
        self.ui_status_tab.store(status_tab, Ordering::Release);
    }

    pub fn reset_app_pulses(&self) {
        for slot in &self.app_pulse_ms {
            slot.store(0, Ordering::Relaxed);
        }
    }

    #[inline]
    pub fn record_pulse(&self, matched: FlowMatch) {
        let now = self.now_ms();
        self.global_last_pulse_ms.store(now, Ordering::Release);
        if let FlowMatch::App(idx) = matched
            && (idx as usize) < MAX_TRACKED_PULSE_SLOTS
        {
            self.app_pulse_ms[idx as usize].store(now, Ordering::Release);
        }
        self.maybe_notify_ui(now, true);
    }

    #[inline]
    pub fn notify_counter_change(&self, affects_apps_footer: bool) {
        if !self.ui_visible.load(Ordering::Acquire) {
            return;
        }
        if !affects_apps_footer && !self.ui_status_tab.load(Ordering::Acquire) {
            return;
        }
        let now = self.now_ms();
        self.maybe_notify_ui(now, false);
    }

    #[inline]
    fn maybe_notify_ui(&self, now: u64, is_pulse: bool) {
        if !self.ui_visible.load(Ordering::Acquire) {
            return;
        }
        let hwnd = self.notify_hwnd.load(Ordering::Acquire);
        let msg = self.notify_msg.load(Ordering::Acquire);
        if hwnd == 0 || msg == 0 {
            return;
        }
        let min_gap = if is_pulse { 110 } else { 250 };
        let prev = self.last_notify_ms.load(Ordering::Acquire);
        if now.saturating_sub(prev) >= min_gap
            && self
                .last_notify_ms
                .compare_exchange(prev, now, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
        {
            unsafe {
                PostMessageW(hwnd as HWND, msg, usize::from(is_pulse), 0);
            }
        }
    }

    pub fn global_pulse_intensity(&self) -> f32 {
        let last = self.global_last_pulse_ms.load(Ordering::Acquire);
        pulse_decay(self.now_ms(), last)
    }

    pub fn app_pulse_at(&self, slot: u16) -> f32 {
        if (slot as usize) >= MAX_TRACKED_PULSE_SLOTS {
            return 0.0;
        }
        let last = self.app_pulse_ms[slot as usize].load(Ordering::Acquire);
        pulse_decay(self.now_ms(), last)
    }

    pub fn snapshot(&self) -> StatsSnapshot {
        StatsSnapshot {
            dpi_bypassed: self.dpi_bypassed.load(Ordering::Relaxed),
            dns_redirected: self.dns_redirected.load(Ordering::Relaxed),
            quic_dropped: self.quic_dropped.load(Ordering::Relaxed),
            passthrough: self.passthrough.load(Ordering::Relaxed),
        }
    }
}

#[inline]
fn pulse_decay(now_ms: u64, last_ms: u64) -> f32 {
    if last_ms == 0 {
        return 0.0;
    }
    let age = now_ms.saturating_sub(last_ms);
    if age >= 920 {
        0.0
    } else {
        let linear = 1.0 - (age as f32 / 920.0);
        linear * linear
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EngineOptions {
    pub profile: DpiProfile,
    pub dns_redir_enabled: bool,
    pub block_quic_for_targets: bool,
}

struct FlowRunner {
    stop_flag: Arc<AtomicBool>,
    handle: HANDLE,
    thread: Option<JoinHandle<()>>,
}

unsafe impl Send for FlowRunner {}

struct RunningHandles {
    stop_flag: Arc<AtomicBool>,
    flow: Option<FlowRunner>,
    net_handle: HANDLE,
    net_thread: Option<JoinHandle<()>>,
    options: EngineOptions,
}

unsafe impl Send for RunningHandles {}

pub struct DpiEngine {
    api: Option<Arc<WinDivertApi>>,
    load_error: Option<String>,
    tracker: FlowTracker,
    stats: Arc<EngineStats>,
    logger: AppLogger,
    running: Mutex<Option<RunningHandles>>,
    active_global: AtomicBool,
    active_targets: Mutex<Vec<String>>,
    options: Mutex<EngineOptions>,
}

impl DpiEngine {
    pub fn new(logger: AppLogger, initial_options: EngineOptions) -> Self {
        let (api, load_error) = match WinDivertApi::load() {
            Ok(loaded) => {
                logger.info(format!(
                    "WinDivert 2.2 yüklendi: {}",
                    loaded.loaded_from().display()
                ));
                (Some(Arc::new(loaded)), None)
            }
            Err(e) => {
                logger.error(e.clone());
                (None, Some(e))
            }
        };

        Self {
            api,
            load_error,
            tracker: FlowTracker::new(),
            stats: Arc::new(EngineStats::default()),
            logger,
            running: Mutex::new(None),
            active_global: AtomicBool::new(false),
            active_targets: Mutex::new(Vec::new()),
            options: Mutex::new(initial_options),
        }
    }

    pub fn driver_ready(&self) -> bool {
        self.api.is_some()
    }

    pub fn load_error(&self) -> Option<&str> {
        self.load_error.as_deref()
    }

    pub fn driver_path(&self) -> Option<String> {
        self.api
            .as_ref()
            .map(|a| a.loaded_from().display().to_string())
    }

    pub fn is_running(&self) -> bool {
        self.running.lock().map(|g| g.is_some()).unwrap_or(false)
    }

    pub fn stats(&self) -> StatsSnapshot {
        self.stats.snapshot()
    }

    pub fn set_ui_notify_target(&self, hwnd: HWND, msg: u32) {
        self.stats.set_ui_notify_target(hwnd, msg);
    }

    pub fn set_ui_state(&self, visible: bool, status_tab: bool) {
        self.stats.set_ui_state(visible, status_tab);
    }

    pub fn global_pulse(&self) -> f32 {
        self.stats.global_pulse_intensity()
    }

    pub fn app_pulse(&self, lower_key: &str) -> f32 {
        self.tracker
            .target_index_for(lower_key)
            .map(|slot| self.stats.app_pulse_at(slot))
            .unwrap_or(0.0)
    }

    pub fn run_reachability_test(&self) -> ReachabilityResult {
        let dpi_active = self.is_running();
        let use_yandex_dns = self
            .options
            .lock()
            .map(|o| o.dns_redir_enabled)
            .unwrap_or(true);

        let dns_start = Instant::now();
        let target_addr = if use_yandex_dns {
            match resolve_a_via_yandex("discord.com") {
                Ok(ip) => SocketAddr::V4(SocketAddrV4::new(ip, 443)),
                Err(e) => {
                    return ReachabilityResult {
                        ok: false,
                        summary: format!("DNS hatası (77.88.8.8:1253): {e}"),
                    };
                }
            }
        } else {
            match ("discord.com", 443).to_socket_addrs().ok().and_then(|mut it| it.next()) {
                Some(addr) => addr,
                None => {
                    return ReachabilityResult {
                        ok: false,
                        summary: "Sistem DNS çözümlemesi başarısız (discord.com)".to_string(),
                    };
                }
            }
        };
        let dns_ms = dns_start.elapsed().as_millis();

        let tls_start = Instant::now();
        let mut stream = match TcpStream::connect_timeout(&target_addr, Duration::from_secs(3)) {
            Ok(s) => s,
            Err(_) => {
                return ReachabilityResult {
                    ok: false,
                    summary: format!("discord.com · DNS {dns_ms} ms · TCP bağlantısı zaman aşımı"),
                };
            }
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));

        let local_port = stream.local_addr().map(|a| a.port()).unwrap_or(0);
        if dpi_active && local_port != 0 {
            self.tracker.set_test_local_port(local_port);
        }

        let hello = build_fake_tls_client_hello("discord.com");
        let mut resp = [0u8; 6];
        let read_res = match stream.write_all(&hello) {
            Ok(()) => stream.read(&mut resp),
            Err(e) => Err(e),
        };

        self.tracker.set_test_local_port(0);

        match read_res {
            Ok(n) if n >= 5 && resp[0] == 0x16 && resp[1] == 0x03 => {
                let tls_ms = tls_start.elapsed().as_millis();
                ReachabilityResult {
                    ok: true,
                    summary: format!(
                        "discord.com · Erişilebilir · DNS {dns_ms} ms · TLS {tls_ms} ms"
                    ),
                }
            }
            _ => {
                let hint = if dpi_active {
                    "TLS yanıtı engellendi — farklı bir DPI yöntemi deneyin"
                } else {
                    "DPI kapalı · TLS engellendi (bir uygulama veya Tüm Sistem açın)"
                };
                ReachabilityResult {
                    ok: false,
                    summary: format!("discord.com · DNS {dns_ms} ms · {hint}"),
                }
            }
        }
    }

    pub fn update_options(&self, new_opts: EngineOptions) -> Result<(), String> {
        let changed = {
            let mut guard = self.options.lock().unwrap();
            if *guard == new_opts {
                false
            } else {
                *guard = new_opts;
                true
            }
        };

        if changed && self.is_running() {
            let is_global = self.active_global.load(Ordering::Acquire);
            let targets = self.active_targets.lock().unwrap().clone();
            self.stop();
            if is_global || !targets.is_empty() {
                self.start_internal(is_global, &targets)?;
            }
        }
        Ok(())
    }

    pub fn set_routing(&self, global_mode: bool, target_paths: Vec<String>) -> Result<(), String> {
        self.active_global.store(global_mode, Ordering::Release);
        {
            let mut guard = self.active_targets.lock().unwrap();
            *guard = target_paths.clone();
        }

        self.tracker.set_global_mode(global_mode);
        self.tracker.set_targets(&target_paths);
        self.stats.reset_app_pulses();

        if !global_mode && target_paths.is_empty() {
            if self.is_running() {
                self.stop();
                self.logger
                    .info("DPI durduruldu — tüm uygulamalar normal interneti kullanıyor.");
            }
            return Ok(());
        }

        flush_windows_dns_cache();

        if !self.is_running() {
            self.start_internal(global_mode, &target_paths)?;
        } else if global_mode {
            // Global mode does not need WINDIVERT_LAYER_FLOW or a flow thread.
            self.stop_flow_if_running();
            self.tracker.clear_runtime_caches();
            self.logger
                .info("Tüm Sistem (Komple Açık) moduna geçildi — tüm uygulamalar DPI'da.");
        } else {
            self.ensure_flow_running()?;
            self.logger.info(format!(
                "Uygulama bazlı moda geçildi ({} uygulama) — DNS önbelleği temizlendi.",
                target_paths.len()
            ));
        }

        Ok(())
    }

    fn spawn_flow_runner(&self, api: &Arc<WinDivertApi>, opts: EngineOptions) -> Result<FlowRunner, String> {
        let flow_filter = build_flow_filter(opts);
        let flow_handle = api.open(
            flow_filter,
            WINDIVERT_LAYER_FLOW,
            0,
            WINDIVERT_FLAG_SNIFF | WINDIVERT_FLAG_RECV_ONLY,
        )?;
        api.set_param(flow_handle, WINDIVERT_PARAM_QUEUE_LENGTH, 2048);
        api.set_param(flow_handle, WINDIVERT_PARAM_QUEUE_TIME, 2000);

        self.tracker.seed_from_system_tables();

        let stop_flag = Arc::new(AtomicBool::new(false));
        let flow_api = Arc::clone(api);
        let flow_tracker = self.tracker.clone();
        let flow_stop = Arc::clone(&stop_flag);
        let flow_handle_raw = flow_handle as usize;

        let flow_thread = thread::Builder::new()
            .name("solodpi-flow".into())
            .stack_size(WORKER_STACK_BYTES)
            .spawn(move || {
                flow_loop(
                    flow_api,
                    flow_handle_raw as HANDLE,
                    flow_tracker,
                    flow_stop,
                );
            })
            .map_err(|e| {
                api.shutdown(flow_handle);
                api.close(flow_handle);
                format!("Flow iş parçacığı başlatılamadı: {e}")
            })?;

        Ok(FlowRunner {
            stop_flag,
            handle: flow_handle,
            thread: Some(flow_thread),
        })
    }

    fn ensure_flow_running(&self) -> Result<(), String> {
        let Some(api) = &self.api else {
            return Ok(());
        };
        let opts = *self.options.lock().unwrap();
        let mut guard = self.running.lock().unwrap();
        if let Some(ref mut r) = *guard
            && r.flow.is_none()
        {
            r.flow = Some(self.spawn_flow_runner(api, opts)?);
        }
        Ok(())
    }

    fn stop_flow_if_running(&self) {
        let runner = {
            let mut guard = self.running.lock().unwrap();
            guard.as_mut().and_then(|r| r.flow.take())
        };
        if let Some(mut fr) = runner {
            fr.stop_flag.store(true, Ordering::SeqCst);
            if let Some(api) = &self.api {
                api.shutdown(fr.handle);
            }
            if let Some(t) = fr.thread.take() {
                let _ = t.join();
            }
            if let Some(api) = &self.api {
                api.close(fr.handle);
            }
        }
    }

    fn start_internal(&self, global_mode: bool, target_paths: &[String]) -> Result<(), String> {
        let api = match &self.api {
            Some(a) => Arc::clone(a),
            None => {
                let err = self
                    .load_error
                    .clone()
                    .unwrap_or_else(|| "WinDivert.dll yüklü değil.".to_string());
                return Err(err);
            }
        };

        let opts = *self.options.lock().unwrap();
        let net_filter = build_network_filter(opts);

        let flow = if global_mode {
            None
        } else {
            Some(self.spawn_flow_runner(&api, opts)?)
        };

        let net_handle = match api.open(&net_filter, WINDIVERT_LAYER_NETWORK, 0, 0) {
            Ok(h) => h,
            Err(e) => {
                if let Some(mut fr) = flow {
                    fr.stop_flag.store(true, Ordering::SeqCst);
                    api.shutdown(fr.handle);
                    if let Some(t) = fr.thread.take() {
                        let _ = t.join();
                    }
                    api.close(fr.handle);
                }
                self.logger.error(e.clone());
                return Err(e);
            }
        };
        api.set_param(net_handle, WINDIVERT_PARAM_QUEUE_LENGTH, 4096);
        api.set_param(net_handle, WINDIVERT_PARAM_QUEUE_SIZE, 8_388_608);
        api.set_param(net_handle, WINDIVERT_PARAM_QUEUE_TIME, 2000);

        let stop_flag = Arc::new(AtomicBool::new(false));
        let net_api = Arc::clone(&api);
        let net_tracker = self.tracker.clone();
        let net_stats = Arc::clone(&self.stats);
        let net_stop = Arc::clone(&stop_flag);
        let net_handle_raw = net_handle as usize;

        let net_thread = thread::Builder::new()
            .name("solodpi-net".into())
            .stack_size(WORKER_STACK_BYTES)
            .spawn(move || {
                network_loop(
                    net_api,
                    net_handle_raw as HANDLE,
                    net_tracker,
                    net_stats,
                    opts,
                    net_stop,
                );
            })
            .map_err(|e| format!("Ağ iş parçacığı başlatılamadı: {e}"))?;

        let mut guard = self.running.lock().unwrap();
        *guard = Some(RunningHandles {
            stop_flag,
            flow,
            net_handle,
            net_thread: Some(net_thread),
            options: opts,
        });

        let scope_str = if global_mode {
            "Tüm Sistem".to_string()
        } else {
            format!("{} uygulama", target_paths.len())
        };
        self.logger.info(format!(
            "DPI motoru başlatıldı ({} | DNS: {} | QUIC: {} | {})",
            opts.profile.short_label(),
            if opts.dns_redir_enabled {
                "77.88.8.8:1253"
            } else {
                "Kapalı"
            },
            if opts.block_quic_for_targets {
                "TCP geçiş"
            } else {
                "Serbest"
            },
            scope_str
        ));
        Ok(())
    }

    pub fn stop(&self) {
        let running = { self.running.lock().unwrap().take() };
        if let Some(mut r) = running {
            r.stop_flag.store(true, Ordering::SeqCst);
            if let Some(ref fr) = r.flow {
                fr.stop_flag.store(true, Ordering::SeqCst);
            }
            if let Some(api) = &self.api {
                if let Some(ref fr) = r.flow {
                    api.shutdown(fr.handle);
                }
                api.shutdown(r.net_handle);
            }
            if let Some(mut fr) = r.flow.take() {
                if let Some(t) = fr.thread.take() {
                    let _ = t.join();
                }
                if let Some(api) = &self.api {
                    api.close(fr.handle);
                }
            }
            if let Some(t) = r.net_thread.take() {
                let _ = t.join();
            }
            if let Some(api) = &self.api {
                api.close(r.net_handle);
            }
            let _ = r.options;
        }
        self.tracker.clear_runtime_caches();
    }
}

impl Drop for DpiEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Kernel-level WINDIVERT_LAYER_FLOW filter scoped strictly to outbound HTTP/HTTPS/QUIC flows,
/// avoiding >95% of unrelated Windows socket wakeups and memory allocations.
pub fn build_flow_filter(opts: EngineOptions) -> &'static str {
    if opts.block_quic_for_targets {
        "outbound and !loopback and ((tcp and (remotePort == 443 or remotePort == 80)) or (udp and remotePort == 443))"
    } else {
        "outbound and !loopback and tcp and (remotePort == 443 or remotePort == 80)"
    }
}

pub fn build_network_filter(opts: EngineOptions) -> String {
    let mut branches: Vec<&'static str> = Vec::with_capacity(6);

    // Match outbound TLS ClientHello packets of any length (including 1460B post-quantum
    // ML-KEM handshakes) without pulling encrypted application data (0x17) into userspace.
    branches.push(
        "(outbound and tcp and tcp.DstPort == 443 and tcp.Ack and tcp.PayloadLength >= 6 and tcp.Payload[0] == 0x16 and tcp.Payload[1] == 0x03 and tcp.Payload[5] == 0x01)",
    );

    // Match outbound plaintext HTTP request headers.
    branches.push(
        "(outbound and tcp and tcp.DstPort == 80 and tcp.Ack and tcp.PayloadLength >= 16 and tcp.PayloadLength <= 1460 and (tcp.Payload[0] == 0x47 or tcp.Payload[0] == 0x50 or tcp.Payload[0] == 0x48 or tcp.Payload[0] == 0x44 or tcp.Payload[0] == 0x4f or tcp.Payload[0] == 0x43))",
    );

    // Auto-TTL samples incoming SYN-ACK TTL to calculate per-server hop distance.
    if opts.profile == DpiProfile::AutoTtl5 {
        branches.push(
            "(inbound and tcp and (tcp.SrcPort == 443 or tcp.SrcPort == 80) and tcp.Syn and tcp.Ack)",
        );
    }

    if opts.block_quic_for_targets {
        branches.push("(outbound and udp and udp.DstPort == 443 and udp.PayloadLength >= 1200)");
    }

    if opts.dns_redir_enabled {
        branches.push("(outbound and udp and udp.DstPort == 53)");
        branches.push(
            "(inbound and udp and udp.SrcPort == 1253 and ((ip and ip.SrcAddr == 77.88.8.8) or (ipv6 and ipv6.SrcAddr == 2a02:6b8::feed:0ff)))",
        );
    }

    format!("!impostor and !loopback and ({})", branches.join(" or "))
}

/// Estimates hop distance from a server's SYN-ACK TTL and returns a safe decoy TTL
/// matching GoodbyeDPI's default `--auto-ttl 1-4-10` curve.
#[inline]
pub fn compute_auto_ttl(server_ttl: u8) -> u8 {
    let initial: u8 = if server_ttl <= 64 {
        64
    } else if server_ttl <= 128 {
        128
    } else {
        255
    };
    let hops = initial.saturating_sub(server_ttl);
    if hops <= 2 {
        return 1;
    }
    let delta = (hops / 4).max(1);
    hops.saturating_sub(delta).clamp(2, 10)
}

fn flow_loop(
    api: Arc<WinDivertApi>,
    handle: HANDLE,
    tracker: FlowTracker,
    stop: Arc<AtomicBool>,
) {
    let mut addr = WinDivertAddress::default();
    while !stop.load(Ordering::Relaxed) {
        match api.recv_event(handle, &mut addr) {
            Ok(()) => {
                let ev = addr.event();
                let flow = unsafe { addr.data.flow };
                if flow.protocol == PROTO_TCP || flow.protocol == PROTO_UDP {
                    if ev == WINDIVERT_EVENT_FLOW_ESTABLISHED {
                        tracker.on_flow_established(
                            flow.protocol,
                            flow.local_port,
                            flow.remote_port,
                            flow.process_id,
                        );
                    } else if ev == WINDIVERT_EVENT_FLOW_DELETED {
                        tracker.on_flow_deleted(
                            flow.protocol,
                            flow.local_port,
                            flow.remote_port,
                        );
                    }
                }
            }
            Err(_) => {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct DnsOriginV4 {
    dst_ip: [u8; 4],
    ts: Instant,
}

#[derive(Clone, Copy)]
struct DnsOriginV6 {
    dst_ip: [u8; 16],
    ts: Instant,
}

#[derive(Clone, Copy)]
pub struct FakePacketSpec {
    pub ttl: Option<u8>,
    pub wrong_seq: bool,
    pub wrong_chksum: bool,
}

fn network_loop(
    api: Arc<WinDivertApi>,
    handle: HANDLE,
    tracker: FlowTracker,
    stats: Arc<EngineStats>,
    opts: EngineOptions,
    stop: Arc<AtomicBool>,
) {
    let mut pkt_buf = [0u8; MAX_PACKET_BUF];
    let mut fake_buf = [0u8; 2048];
    let mut seg1_buf = [0u8; 2048];
    let mut seg2_buf = [0u8; 2048];
    let mut icmp_buf = [0u8; 160];
    let fake_tls_payload = build_fake_tls_client_hello("www.w3.org");

    let mut dns_v4_map: HashMap<u16, DnsOriginV4> = HashMap::new();
    let mut dns_v6_map: HashMap<u16, DnsOriginV6> = HashMap::new();
    let mut synack_ttl_map: HashMap<u16, u8> = HashMap::new();
    let mut last_dns_prune = Instant::now();

    let mut addr = WinDivertAddress::default();

    while !stop.load(Ordering::Relaxed) {
        let pkt_len = match api.recv(handle, &mut pkt_buf, &mut addr) {
            Ok(n) if n >= 20 => n,
            Ok(_) => continue,
            Err(_) => {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                continue;
            }
        };

        let pkt = &mut pkt_buf[..pkt_len];
        let version = pkt[0] >> 4;
        let is_ipv6 = version == 6;

        let (effective_len, ip_hdr_len, proto) = if !is_ipv6 && version == 4 {
            let ihl = ((pkt[0] & 0x0F) as usize) * 4;
            let ip_total = u16::from_be_bytes([pkt[2], pkt[3]]) as usize;
            let eff = if ip_total >= ihl && ip_total <= pkt_len {
                ip_total
            } else {
                pkt_len
            };
            if ihl < 20 || eff < ihl {
                let _ = api.send(handle, pkt, &addr);
                continue;
            }
            (eff, ihl, pkt[9])
        } else if is_ipv6 && pkt_len >= 40 {
            let v6_plen = u16::from_be_bytes([pkt[4], pkt[5]]) as usize;
            let eff = (40 + v6_plen).min(pkt_len);
            (eff, 40, pkt[6])
        } else {
            let _ = api.send(handle, pkt, &addr);
            continue;
        };
        let pkt = &mut pkt_buf[..effective_len];
        let pkt_len = effective_len;

        // Inbound SYN-ACK TTL sampling for Auto-TTL mode
        if proto == PROTO_TCP && !addr.outbound() && opts.profile == DpiProfile::AutoTtl5 {
            if pkt_len >= ip_hdr_len + 20 {
                let local_port = u16::from_be_bytes([pkt[ip_hdr_len + 2], pkt[ip_hdr_len + 3]]);
                let server_ttl = if is_ipv6 { pkt[7] } else { pkt[8] };
                if synack_ttl_map.len() > 2048 {
                    synack_ttl_map.clear();
                }
                synack_ttl_map.insert(local_port, compute_auto_ttl(server_ttl));
            }
            let _ = api.send(handle, pkt, &addr);
            continue;
        }

        // UDP handling: target-only QUIC fast-reject & DNS redirect
        if proto == PROTO_UDP && pkt_len >= ip_hdr_len + 8 {
            let src_port = u16::from_be_bytes([pkt[ip_hdr_len], pkt[ip_hdr_len + 1]]);
            let dst_port = u16::from_be_bytes([pkt[ip_hdr_len + 2], pkt[ip_hdr_len + 3]]);
            let payload_start = ip_hdr_len + 8;

            if addr.outbound() && dst_port == 443 && opts.block_quic_for_targets {
                let is_quic_initial =
                    pkt_len > payload_start && (pkt[payload_start] & 0x80) != 0;
                if is_quic_initial
                    && let Some(matched) =
                        tracker.match_target_flow(PROTO_UDP, src_port, dst_port)
                {
                    if let Some(icmp_len) =
                        build_icmp_port_unreachable(pkt, ip_hdr_len, is_ipv6, &mut icmp_buf)
                    {
                        let mut icmp_addr = addr;
                        icmp_addr.set_outbound(false);
                        icmp_addr.clear_checksum_flags();
                        api.calc_checksums(&mut icmp_buf[..icmp_len], &mut icmp_addr, 0);
                        let _ = api.send(handle, &icmp_buf[..icmp_len], &icmp_addr);
                    }
                    stats.quic_dropped.fetch_add(1, Ordering::Relaxed);
                    stats.record_pulse(matched);
                    continue;
                }
                stats.passthrough.fetch_add(1, Ordering::Relaxed);
                stats.notify_counter_change(false);
                let _ = api.send(handle, pkt, &addr);
                continue;
            }

            if addr.outbound() && dst_port == 53 && opts.dns_redir_enabled && tracker.has_targets()
            {
                if last_dns_prune.elapsed() > Duration::from_secs(30) {
                    let cutoff = Instant::now() - Duration::from_secs(30);
                    dns_v4_map.retain(|_, v| v.ts > cutoff);
                    dns_v6_map.retain(|_, v| v.ts > cutoff);
                    last_dns_prune = Instant::now();
                }

                if !is_ipv6 {
                    let mut orig_dst = [0u8; 4];
                    orig_dst.copy_from_slice(&pkt[16..20]);
                    if !is_loopback_v4(&orig_dst) {
                        dns_v4_map.insert(
                            src_port,
                            DnsOriginV4 {
                                dst_ip: orig_dst,
                                ts: Instant::now(),
                            },
                        );
                        pkt[16..20].copy_from_slice(&DNS_V4_ADDR);
                        pkt[ip_hdr_len + 2..ip_hdr_len + 4]
                            .copy_from_slice(&DNS_V4_PORT.to_be_bytes());
                        addr.clear_checksum_flags();
                        api.calc_checksums(pkt, &mut addr, 0);
                        stats.dns_redirected.fetch_add(1, Ordering::Relaxed);
                        stats.notify_counter_change(true);
                    }
                } else {
                    let mut orig_dst = [0u8; 16];
                    orig_dst.copy_from_slice(&pkt[24..40]);
                    if !is_loopback_v6(&orig_dst) {
                        dns_v6_map.insert(
                            src_port,
                            DnsOriginV6 {
                                dst_ip: orig_dst,
                                ts: Instant::now(),
                            },
                        );
                        pkt[24..40].copy_from_slice(&DNS_V6_ADDR);
                        pkt[ip_hdr_len + 2..ip_hdr_len + 4]
                            .copy_from_slice(&DNS_V6_PORT.to_be_bytes());
                        addr.clear_checksum_flags();
                        api.calc_checksums(pkt, &mut addr, 0);
                        stats.dns_redirected.fetch_add(1, Ordering::Relaxed);
                        stats.notify_counter_change(true);
                    }
                }

                let _ = api.send(handle, pkt, &addr);
                continue;
            }

            if !addr.outbound()
                && opts.dns_redir_enabled
                && ((!is_ipv6 && src_port == DNS_V4_PORT) || (is_ipv6 && src_port == DNS_V6_PORT))
            {
                if !is_ipv6 && pkt[12..16] == DNS_V4_ADDR {
                    if let Some(orig) = dns_v4_map.get(&dst_port) {
                        pkt[12..16].copy_from_slice(&orig.dst_ip);
                        pkt[ip_hdr_len..ip_hdr_len + 2].copy_from_slice(&53u16.to_be_bytes());
                        addr.clear_checksum_flags();
                        api.calc_checksums(pkt, &mut addr, 0);
                    }
                } else if is_ipv6
                    && pkt[8..24] == DNS_V6_ADDR
                    && let Some(orig) = dns_v6_map.get(&dst_port)
                {
                    pkt[8..24].copy_from_slice(&orig.dst_ip);
                    pkt[ip_hdr_len..ip_hdr_len + 2].copy_from_slice(&53u16.to_be_bytes());
                    addr.clear_checksum_flags();
                    api.calc_checksums(pkt, &mut addr, 0);
                }
                let _ = api.send(handle, pkt, &addr);
                continue;
            }

            let _ = api.send(handle, pkt, &addr);
            continue;
        }

        // Outbound TCP DPI bypass (strictly scoped to selected apps or global mode)
        if proto == PROTO_TCP && addr.outbound() && pkt_len >= ip_hdr_len + 20 {
            if (!is_ipv6 && is_private_v4(&pkt[16..20]))
                || (is_ipv6 && is_private_v6(&pkt[24..40]))
            {
                let _ = api.send(handle, pkt, &addr);
                continue;
            }

            let src_port = u16::from_be_bytes([pkt[ip_hdr_len], pkt[ip_hdr_len + 1]]);
            let dst_port = u16::from_be_bytes([pkt[ip_hdr_len + 2], pkt[ip_hdr_len + 3]]);
            let tcp_hdr_len = ((pkt[ip_hdr_len + 12] >> 4) as usize) * 4;
            let hdr_len = ip_hdr_len + tcp_hdr_len;

            if tcp_hdr_len < 20 || pkt_len <= hdr_len {
                let _ = api.send(handle, pkt, &addr);
                continue;
            }

            let payload = &pkt[hdr_len..];
            let is_https_hello = dst_port == 443 && is_tls_client_hello(payload);
            let is_http_req = dst_port == 80 && is_http_request(payload);

            if (is_https_hello || is_http_req) && payload.len() > FRAG_SIZE {
                if let Some(matched) =
                    tracker.match_target_flow(PROTO_TCP, src_port, dst_port)
                {
                    let (fake_spec, use_reverse_frag) = match opts.profile {
                        DpiProfile::TurkeyStandard => (
                            FakePacketSpec {
                                ttl: Some(FAKE_TTL_DEFAULT),
                                wrong_seq: false,
                                wrong_chksum: false,
                            },
                            true,
                        ),
                        DpiProfile::AutoTtl5 => {
                            let ttl = synack_ttl_map
                                .remove(&src_port)
                                .unwrap_or(FAKE_TTL_DEFAULT);
                            (
                                FakePacketSpec {
                                    ttl: Some(ttl),
                                    wrong_seq: false,
                                    wrong_chksum: false,
                                },
                                true,
                            )
                        }
                        DpiProfile::Superonline9 => (
                            FakePacketSpec {
                                ttl: None,
                                wrong_seq: true,
                                wrong_chksum: true,
                            },
                            true,
                        ),
                        DpiProfile::SuperonlineTtl3 => (
                            FakePacketSpec {
                                ttl: Some(FAKE_TTL_SUPERONLINE),
                                wrong_seq: false,
                                wrong_chksum: false,
                            },
                            false,
                        ),
                    };

                    let fake_payload: &[u8] = if is_https_hello {
                        &fake_tls_payload
                    } else {
                        FAKE_HTTP_PAYLOAD
                    };
                    if let Some(fake_len) = build_fake_tcp_packet(
                        pkt,
                        ip_hdr_len,
                        hdr_len,
                        is_ipv6,
                        fake_payload,
                        fake_spec,
                        &mut fake_buf,
                    ) {
                        let mut fake_addr = addr;
                        fake_addr.clear_checksum_flags();
                        api.calc_checksums(&mut fake_buf[..fake_len], &mut fake_addr, 0);
                        if fake_spec.wrong_chksum {
                            corrupt_tcp_checksum(&mut fake_buf[..fake_len], ip_hdr_len);
                        }
                        let _ = api.send(handle, &fake_buf[..fake_len], &fake_addr);
                    }

                    if use_reverse_frag {
                        if let Some((seg1_len, seg2_len)) = fragment_tcp_packet(
                            pkt,
                            ip_hdr_len,
                            hdr_len,
                            is_ipv6,
                            FRAG_SIZE,
                            &mut seg1_buf,
                            &mut seg2_buf,
                        ) {
                            let mut addr2 = addr;
                            addr2.clear_checksum_flags();
                            api.calc_checksums(&mut seg2_buf[..seg2_len], &mut addr2, 0);

                            let mut addr1 = addr;
                            addr1.clear_checksum_flags();
                            api.calc_checksums(&mut seg1_buf[..seg1_len], &mut addr1, 0);

                            let _ = api.send(handle, &seg2_buf[..seg2_len], &addr2);
                            let _ = api.send(handle, &seg1_buf[..seg1_len], &addr1);

                            stats.dpi_bypassed.fetch_add(1, Ordering::Relaxed);
                            stats.record_pulse(matched);
                            continue;
                        }
                    } else {
                        // TTL-3 profile sends the original packet unfragmented after decoy
                        let _ = api.send(handle, pkt, &addr);
                        stats.dpi_bypassed.fetch_add(1, Ordering::Relaxed);
                        stats.record_pulse(matched);
                        continue;
                    }
                } else {
                    stats.passthrough.fetch_add(1, Ordering::Relaxed);
                    stats.notify_counter_change(false);
                }
            }
        }

        let _ = api.send(handle, pkt, &addr);
    }
}

#[inline]
pub fn corrupt_tcp_checksum(pkt: &mut [u8], ip_hdr_len: usize) {
    if pkt.len() >= ip_hdr_len + 18 {
        let cur = u16::from_be_bytes([pkt[ip_hdr_len + 16], pkt[ip_hdr_len + 17]]);
        let bad = cur.wrapping_add(1);
        pkt[ip_hdr_len + 16..ip_hdr_len + 18].copy_from_slice(&bad.to_be_bytes());
    }
}

#[inline]
pub fn is_tls_client_hello(payload: &[u8]) -> bool {
    payload.len() >= 6
        && payload[0] == 0x16
        && payload[1] == 0x03
        && payload[2] <= 0x03
        && payload[5] == 0x01
}

#[inline]
pub fn is_http_request(payload: &[u8]) -> bool {
    if payload.len() < 16 {
        return false;
    }
    payload.starts_with(b"GET ")
        || payload.starts_with(b"POST ")
        || payload.starts_with(b"HEAD ")
        || payload.starts_with(b"PUT ")
        || payload.starts_with(b"DELETE ")
        || payload.starts_with(b"OPTIONS ")
        || payload.starts_with(b"CONNECT ")
        || payload.starts_with(b"PATCH ")
}

#[inline]
fn is_loopback_v4(ip: &[u8]) -> bool {
    ip[0] == 127
}

#[inline]
fn is_loopback_v6(ip: &[u8]) -> bool {
    ip[..15].iter().all(|&b| b == 0) && ip[15] == 1
}

#[inline]
fn is_private_v4(ip: &[u8]) -> bool {
    ip[0] == 10
        || ip[0] == 127
        || (ip[0] == 192 && ip[1] == 168)
        || (ip[0] == 172 && (16..=31).contains(&ip[1]))
        || (ip[0] == 169 && ip[1] == 254)
}

#[inline]
fn is_private_v6(ip: &[u8]) -> bool {
    is_loopback_v6(ip)
        || (ip[0] == 0xfe && (ip[1] & 0xc0) == 0x80)
        || (ip[0] & 0xfe) == 0xfc
}

/// Builds a decoy TCP packet cloning IP/TCP headers from `orig_pkt` according to `spec`.
pub fn build_fake_tcp_packet(
    orig_pkt: &[u8],
    ip_hdr_len: usize,
    hdr_len: usize,
    is_ipv6: bool,
    fake_payload: &[u8],
    spec: FakePacketSpec,
    out_buf: &mut [u8],
) -> Option<usize> {
    let total_len = hdr_len + fake_payload.len();
    if total_len > out_buf.len() || total_len > 1460 {
        return None;
    }

    out_buf[..hdr_len].copy_from_slice(&orig_pkt[..hdr_len]);
    out_buf[hdr_len..total_len].copy_from_slice(fake_payload);

    if !is_ipv6 {
        out_buf[2..4].copy_from_slice(&(total_len as u16).to_be_bytes());
        if let Some(ttl) = spec.ttl {
            out_buf[8] = ttl;
        }
        out_buf[10] = 0;
        out_buf[11] = 0;
        let id = u16::from_be_bytes([out_buf[4], out_buf[5]]);
        out_buf[4..6].copy_from_slice(&id.wrapping_sub(1).to_be_bytes());
    } else {
        let v6_payload_len = (total_len - 40) as u16;
        out_buf[4..6].copy_from_slice(&v6_payload_len.to_be_bytes());
        if let Some(ttl) = spec.ttl {
            out_buf[7] = ttl;
        }
    }

    if spec.wrong_seq {
        let seq = u32::from_be_bytes([
            out_buf[ip_hdr_len + 4],
            out_buf[ip_hdr_len + 5],
            out_buf[ip_hdr_len + 6],
            out_buf[ip_hdr_len + 7],
        ]);
        let ack = u32::from_be_bytes([
            out_buf[ip_hdr_len + 8],
            out_buf[ip_hdr_len + 9],
            out_buf[ip_hdr_len + 10],
            out_buf[ip_hdr_len + 11],
        ]);
        out_buf[ip_hdr_len + 4..ip_hdr_len + 8]
            .copy_from_slice(&seq.wrapping_sub(WRONG_SEQ_OFFSET).to_be_bytes());
        out_buf[ip_hdr_len + 8..ip_hdr_len + 12]
            .copy_from_slice(&ack.wrapping_sub(WRONG_ACK_OFFSET).to_be_bytes());
    }

    out_buf[ip_hdr_len + 16] = 0;
    out_buf[ip_hdr_len + 17] = 0;

    Some(total_len)
}

pub fn fragment_tcp_packet(
    orig_pkt: &[u8],
    ip_hdr_len: usize,
    hdr_len: usize,
    is_ipv6: bool,
    split_pos: usize,
    seg1_buf: &mut [u8],
    seg2_buf: &mut [u8],
) -> Option<(usize, usize)> {
    let payload_len = orig_pkt.len().checked_sub(hdr_len)?;
    if payload_len <= split_pos || split_pos == 0 {
        return None;
    }

    let seg1_len = hdr_len + split_pos;
    let seg2_payload_len = payload_len - split_pos;
    let seg2_len = hdr_len + seg2_payload_len;

    if seg1_len > seg1_buf.len() || seg2_len > seg2_buf.len() {
        return None;
    }

    seg1_buf[..seg1_len].copy_from_slice(&orig_pkt[..seg1_len]);
    if !is_ipv6 {
        seg1_buf[2..4].copy_from_slice(&(seg1_len as u16).to_be_bytes());
        seg1_buf[10] = 0;
        seg1_buf[11] = 0;
    } else {
        seg1_buf[4..6].copy_from_slice(&((seg1_len - 40) as u16).to_be_bytes());
    }
    seg1_buf[ip_hdr_len + 16] = 0;
    seg1_buf[ip_hdr_len + 17] = 0;

    seg2_buf[..hdr_len].copy_from_slice(&orig_pkt[..hdr_len]);
    seg2_buf[hdr_len..seg2_len].copy_from_slice(&orig_pkt[hdr_len + split_pos..]);

    let orig_seq = u32::from_be_bytes([
        orig_pkt[ip_hdr_len + 4],
        orig_pkt[ip_hdr_len + 5],
        orig_pkt[ip_hdr_len + 6],
        orig_pkt[ip_hdr_len + 7],
    ]);
    let seq2 = orig_seq.wrapping_add(split_pos as u32);
    seg2_buf[ip_hdr_len + 4..ip_hdr_len + 8].copy_from_slice(&seq2.to_be_bytes());

    if !is_ipv6 {
        seg2_buf[2..4].copy_from_slice(&(seg2_len as u16).to_be_bytes());
        seg2_buf[10] = 0;
        seg2_buf[11] = 0;
        let id = u16::from_be_bytes([seg2_buf[4], seg2_buf[5]]);
        seg2_buf[4..6].copy_from_slice(&id.wrapping_add(1).to_be_bytes());
    } else {
        seg2_buf[4..6].copy_from_slice(&((seg2_len - 40) as u16).to_be_bytes());
    }
    seg2_buf[ip_hdr_len + 16] = 0;
    seg2_buf[ip_hdr_len + 17] = 0;

    Some((seg1_len, seg2_len))
}

pub fn build_fake_tls_client_hello(sni: &str) -> Vec<u8> {
    let sni_bytes = sni.as_bytes();
    let mut extensions = Vec::with_capacity(256);

    let server_name_list_len = (3 + sni_bytes.len()) as u16;
    let sni_ext_len = 2 + server_name_list_len;
    extensions.extend_from_slice(&0x0000u16.to_be_bytes());
    extensions.extend_from_slice(&sni_ext_len.to_be_bytes());
    extensions.extend_from_slice(&server_name_list_len.to_be_bytes());
    extensions.push(0x00);
    extensions.extend_from_slice(&(sni_bytes.len() as u16).to_be_bytes());
    extensions.extend_from_slice(sni_bytes);

    extensions.extend_from_slice(&[0x00, 0x17, 0x00, 0x00]);
    extensions.extend_from_slice(&[0xff, 0x01, 0x00, 0x01, 0x00]);
    extensions.extend_from_slice(&[
        0x00, 0x0a, 0x00, 0x08, 0x00, 0x06, 0x00, 0x1d, 0x00, 0x17, 0x00, 0x18,
    ]);
    extensions.extend_from_slice(&[0x00, 0x0b, 0x00, 0x02, 0x01, 0x00]);
    extensions.extend_from_slice(&[
        0x00, 0x10, 0x00, 0x0e, 0x00, 0x0c, 0x02, b'h', b'2', 0x08, b'h', b't', b't', b'p', b'/',
        b'1', b'.', b'1',
    ]);
    extensions.extend_from_slice(&[
        0x00, 0x0d, 0x00, 0x12, 0x00, 0x10, 0x04, 0x03, 0x08, 0x04, 0x04, 0x01, 0x05, 0x03, 0x08,
        0x05, 0x05, 0x01, 0x08, 0x06, 0x06, 0x01,
    ]);
    extensions.extend_from_slice(&[0x00, 0x2b, 0x00, 0x05, 0x04, 0x03, 0x04, 0x03, 0x03]);
    extensions.extend_from_slice(&[0x00, 0x2d, 0x00, 0x02, 0x01, 0x01]);
    extensions.extend_from_slice(&[0x00, 0x33, 0x00, 0x26, 0x00, 0x24, 0x00, 0x1d, 0x00, 0x20]);
    extensions.extend_from_slice(&[
        0x3a, 0x7c, 0x91, 0x44, 0x2b, 0xe8, 0x51, 0x09, 0xd4, 0x6f, 0x82, 0x15, 0x9e, 0xa3, 0x47,
        0xc0, 0x11, 0x58, 0x6b, 0xfe, 0x23, 0x89, 0x74, 0xcd, 0x0a, 0xb1, 0x3e, 0x55, 0x62, 0x97,
        0x4c, 0x18,
    ]);

    let mut body = Vec::with_capacity(512);
    body.extend_from_slice(&[0x03, 0x03]);
    body.extend_from_slice(&[
        0x9a, 0x8f, 0xa7, 0x6a, 0x5d, 0x57, 0xf3, 0x62, 0x19, 0xbe, 0x46, 0x82, 0x45, 0xe2, 0x59,
        0x5c, 0xb4, 0x48, 0x31, 0x12, 0x15, 0x14, 0x79, 0x2c, 0xaa, 0xcd, 0xea, 0xda, 0xf0, 0xe1,
        0xfd, 0xbb,
    ]);
    body.push(32);
    body.extend_from_slice(&[
        0xf4, 0x83, 0x2a, 0x94, 0xf1, 0x48, 0x3b, 0x9d, 0xb6, 0x74, 0xba, 0x3c, 0x81, 0x63, 0xbc,
        0x18, 0xcc, 0x14, 0x45, 0x57, 0x6c, 0x80, 0xf9, 0x25, 0xcf, 0x9c, 0x86, 0x60, 0x50, 0x31,
        0x2e, 0xe9,
    ]);
    let ciphers: &[u8] = &[
        0x13, 0x01, 0x13, 0x03, 0x13, 0x02, 0xc0, 0x2b, 0xc0, 0x2f, 0xcc, 0xa9, 0xcc, 0xa8, 0xc0,
        0x2c, 0xc0, 0x30, 0xc0, 0x0a, 0xc0, 0x09, 0xc0, 0x13, 0xc0, 0x14, 0x00, 0x33, 0x00, 0x39,
        0x00, 0x2f, 0x00, 0x35,
    ];
    body.extend_from_slice(&(ciphers.len() as u16).to_be_bytes());
    body.extend_from_slice(ciphers);
    body.extend_from_slice(&[0x01, 0x00]);
    body.extend_from_slice(&(extensions.len() as u16).to_be_bytes());
    body.extend_from_slice(&extensions);

    let hs_len = body.len();
    let record_len = (hs_len + 4) as u16;

    let mut pkt = Vec::with_capacity(5 + hs_len + 4);
    pkt.extend_from_slice(&[0x16, 0x03, 0x01]);
    pkt.extend_from_slice(&record_len.to_be_bytes());
    pkt.push(0x01);
    pkt.push(((hs_len >> 16) & 0xFF) as u8);
    pkt.push(((hs_len >> 8) & 0xFF) as u8);
    pkt.push((hs_len & 0xFF) as u8);
    pkt.extend_from_slice(&body);
    pkt
}

pub fn build_icmp_port_unreachable(
    orig_pkt: &[u8],
    ip_hdr_len: usize,
    is_ipv6: bool,
    out_buf: &mut [u8],
) -> Option<usize> {
    let quoted_len = ip_hdr_len + 8;
    if orig_pkt.len() < quoted_len {
        return None;
    }

    if !is_ipv6 {
        let total_len = 20 + 8 + quoted_len;
        if total_len > out_buf.len() {
            return None;
        }
        out_buf[..total_len].fill(0);
        out_buf[0] = 0x45;
        out_buf[2..4].copy_from_slice(&(total_len as u16).to_be_bytes());
        out_buf[8] = 64;
        out_buf[9] = 1;
        out_buf[12..16].copy_from_slice(&orig_pkt[16..20]);
        out_buf[16..20].copy_from_slice(&orig_pkt[12..16]);
        out_buf[20] = 3;
        out_buf[21] = 3;
        out_buf[28..total_len].copy_from_slice(&orig_pkt[..quoted_len]);
        Some(total_len)
    } else {
        let icmp_payload_len = 8 + quoted_len;
        let total_len = 40 + icmp_payload_len;
        if total_len > out_buf.len() {
            return None;
        }
        out_buf[..total_len].fill(0);
        out_buf[0] = 0x60;
        out_buf[4..6].copy_from_slice(&(icmp_payload_len as u16).to_be_bytes());
        out_buf[6] = 58;
        out_buf[7] = 64;
        out_buf[8..24].copy_from_slice(&orig_pkt[24..40]);
        out_buf[24..40].copy_from_slice(&orig_pkt[8..24]);
        out_buf[40] = 1;
        out_buf[41] = 4;
        out_buf[48..total_len].copy_from_slice(&orig_pkt[..quoted_len]);
        Some(total_len)
    }
}

#[derive(Clone, Debug)]
pub struct ReachabilityResult {
    pub ok: bool,
    pub summary: String,
}

pub fn build_dns_a_query(domain: &str, tx_id: u16) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(64);
    pkt.extend_from_slice(&tx_id.to_be_bytes());
    pkt.extend_from_slice(&[0x01, 0x00]);
    pkt.extend_from_slice(&[0x00, 0x01]);
    pkt.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    for label in domain.split('.') {
        if !label.is_empty() && label.len() <= 63 {
            pkt.push(label.len() as u8);
            pkt.extend_from_slice(label.as_bytes());
        }
    }
    pkt.push(0x00);
    pkt.extend_from_slice(&[0x00, 0x01]);
    pkt.extend_from_slice(&[0x00, 0x01]);
    pkt
}

pub fn parse_dns_a_response(buf: &[u8], expected_tx_id: u16) -> Option<Ipv4Addr> {
    if buf.len() < 12 {
        return None;
    }
    let tx_id = u16::from_be_bytes([buf[0], buf[1]]);
    if tx_id != expected_tx_id {
        return None;
    }
    let qd_count = u16::from_be_bytes([buf[4], buf[5]]) as usize;
    let an_count = u16::from_be_bytes([buf[6], buf[7]]) as usize;
    if an_count == 0 {
        return None;
    }

    let mut pos = 12usize;
    for _ in 0..qd_count {
        pos = skip_dns_name(buf, pos)?;
        pos = pos.checked_add(4)?;
        if pos > buf.len() {
            return None;
        }
    }

    for _ in 0..an_count {
        pos = skip_dns_name(buf, pos)?;
        if pos + 10 > buf.len() {
            return None;
        }
        let rtype = u16::from_be_bytes([buf[pos], buf[pos + 1]]);
        let rclass = u16::from_be_bytes([buf[pos + 2], buf[pos + 3]]);
        let rdlen = u16::from_be_bytes([buf[pos + 8], buf[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > buf.len() {
            return None;
        }
        if rtype == 1 && rclass == 1 && rdlen == 4 {
            return Some(Ipv4Addr::new(
                buf[pos],
                buf[pos + 1],
                buf[pos + 2],
                buf[pos + 3],
            ));
        }
        pos += rdlen;
    }
    None
}

fn skip_dns_name(buf: &[u8], mut pos: usize) -> Option<usize> {
    let mut jumps = 0;
    while pos < buf.len() {
        let len = buf[pos];
        if len == 0 {
            return Some(pos + 1);
        }
        if (len & 0xC0) == 0xC0 {
            if pos + 2 > buf.len() {
                return None;
            }
            return Some(pos + 2);
        }
        pos = pos.checked_add(1 + len as usize)?;
        jumps += 1;
        if jumps > 64 {
            return None;
        }
    }
    None
}

fn resolve_a_via_yandex(domain: &str) -> Result<Ipv4Addr, String> {
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("UDP soket hatası: {e}"))?;
    let _ = sock.set_read_timeout(Some(Duration::from_millis(2500)));
    let _ = sock.set_write_timeout(Some(Duration::from_millis(2500)));

    let tx_id = 0x50D1u16;
    let query = build_dns_a_query(domain, tx_id);
    let dns_addr = SocketAddrV4::new(
        Ipv4Addr::new(DNS_V4_ADDR[0], DNS_V4_ADDR[1], DNS_V4_ADDR[2], DNS_V4_ADDR[3]),
        DNS_V4_PORT,
    );
    sock.send_to(&query, dns_addr)
        .map_err(|_| "Gönderilemedi".to_string())?;

    let mut buf = [0u8; 512];
    let (n, _) = sock
        .recv_from(&mut buf)
        .map_err(|_| "Zaman aşımı".to_string())?;
    parse_dns_a_response(&buf[..n], tx_id).ok_or_else(|| "Geçersiz DNS yanıtı".to_string())
}

pub fn flush_windows_dns_cache() {
    type FnDnsFlushResolverCache = unsafe extern "system" fn() -> i32;
    let wide: Vec<u16> = OsStr::new("dnsapi.dll")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let module = LoadLibraryW(wide.as_ptr());
        if module.is_null() {
            return;
        }
        if let Some(sym) = GetProcAddress(module, c"DnsFlushResolverCache".as_ptr().cast()) {
            let flush: FnDnsFlushResolverCache =
                std::mem::transmute::<unsafe extern "system" fn() -> isize, FnDnsFlushResolverCache>(
                    sym,
                );
            let _ = flush();
        }
        FreeLibrary(module);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_tls_client_hello_is_valid_framing() {
        let pkt = build_fake_tls_client_hello("www.w3.org");
        assert!(is_tls_client_hello(&pkt));
        let rec_len = u16::from_be_bytes([pkt[3], pkt[4]]) as usize;
        assert_eq!(rec_len + 5, pkt.len());
        let hs_len = ((pkt[6] as usize) << 16) | ((pkt[7] as usize) << 8) | (pkt[8] as usize);
        assert_eq!(hs_len + 4, rec_len);
        assert!(pkt.windows(10).any(|w| w == b"www.w3.org"));
    }

    #[test]
    fn tcp_fragmentation_preserves_payload_and_advances_seq() {
        let mut orig = vec![0u8; 50];
        orig[0] = 0x45;
        orig[2..4].copy_from_slice(&50u16.to_be_bytes());
        orig[4..6].copy_from_slice(&100u16.to_be_bytes());
        orig[8] = 128;
        orig[9] = 6;
        orig[20 + 4..20 + 8].copy_from_slice(&1000u32.to_be_bytes());
        orig[20 + 12] = 0x50;
        orig[40..50].copy_from_slice(b"0123456789");

        let mut seg1 = vec![0u8; 256];
        let mut seg2 = vec![0u8; 256];
        let (l1, l2) = fragment_tcp_packet(&orig, 20, 40, false, 2, &mut seg1, &mut seg2).unwrap();

        assert_eq!(l1, 42);
        assert_eq!(l2, 48);
        assert_eq!(&seg1[40..42], b"01");
        assert_eq!(&seg2[40..48], b"23456789");
        assert_eq!(u32::from_be_bytes(seg1[24..28].try_into().unwrap()), 1000);
        assert_eq!(u32::from_be_bytes(seg2[24..28].try_into().unwrap()), 1002);
        assert_eq!(u16::from_be_bytes(seg1[2..4].try_into().unwrap()), 42);
        assert_eq!(u16::from_be_bytes(seg2[2..4].try_into().unwrap()), 48);
        assert_eq!(u16::from_be_bytes(seg2[4..6].try_into().unwrap()), 101);
    }

    #[test]
    fn fake_packet_supports_ttl_and_wrong_seq_profiles() {
        let mut orig = vec![0u8; 50];
        orig[0] = 0x45;
        orig[2..4].copy_from_slice(&50u16.to_be_bytes());
        orig[8] = 128;
        orig[9] = 6;
        orig[24..28].copy_from_slice(&100_000u32.to_be_bytes());
        orig[28..32].copy_from_slice(&200_000u32.to_be_bytes());
        orig[20 + 12] = 0x50;

        let fake_tls = build_fake_tls_client_hello("www.w3.org");
        let mut out = vec![0u8; 2048];

        // Profile 1: TTL=5
        let len = build_fake_tcp_packet(
            &orig,
            20,
            40,
            false,
            &fake_tls,
            FakePacketSpec {
                ttl: Some(FAKE_TTL_DEFAULT),
                wrong_seq: false,
                wrong_chksum: false,
            },
            &mut out,
        )
        .expect("should build ttl5 packet");
        assert_eq!(len, 40 + fake_tls.len());
        assert_eq!(out[8], 5);

        // Profile 3: Superonline -9 (preserves TTL, shifts seq/ack, corrupts checksum)
        let len9 = build_fake_tcp_packet(
            &orig,
            20,
            40,
            false,
            &fake_tls,
            FakePacketSpec {
                ttl: None,
                wrong_seq: true,
                wrong_chksum: true,
            },
            &mut out,
        )
        .expect("should build -9 packet");
        assert_eq!(out[8], 128);
        assert_eq!(
            u32::from_be_bytes(out[24..28].try_into().unwrap()),
            100_000 - WRONG_SEQ_OFFSET
        );
        assert_eq!(
            u32::from_be_bytes(out[28..32].try_into().unwrap()),
            200_000 - WRONG_ACK_OFFSET
        );
        out[36..38].copy_from_slice(&0x1234u16.to_be_bytes());
        corrupt_tcp_checksum(&mut out[..len9], 20);
        assert_eq!(u16::from_be_bytes(out[36..38].try_into().unwrap()), 0x1235);
    }

    #[test]
    fn auto_ttl_computes_safe_hop_distance() {
        // Server 8 hops away (TTL 56 from 64) -> fake TTL 6 (expires before server)
        assert_eq!(compute_auto_ttl(56), 6);
        // Server 4 hops away (TTL 60 from 64) -> fake TTL 3
        assert_eq!(compute_auto_ttl(60), 3);
        // Server 20 hops away (TTL 44 from 64) -> clamped to max 10
        assert_eq!(compute_auto_ttl(44), 10);
        // Windows server 10 hops away (TTL 118 from 128) -> fake TTL 8
        assert_eq!(compute_auto_ttl(118), 8);
    }

    #[test]
    fn network_filter_captures_mlkem_client_hello_and_matches_options() {
        let f = build_network_filter(EngineOptions {
            profile: DpiProfile::AutoTtl5,
            dns_redir_enabled: true,
            block_quic_for_targets: true,
        });
        assert!(!f.contains('/'));
        assert!(f.contains("tcp.Payload[0] == 0x16"));
        assert!(f.contains("tcp.Payload[5] == 0x01"));
        assert!(!f.contains("<= 1200"));
        assert!(f.contains("tcp.Syn and tcp.Ack"));
        assert!(f.contains("77.88.8.8"));
        assert!(f.contains("1253"));
        assert!(f.contains("udp.DstPort == 443"));
    }

    #[test]
    fn large_mlkem_client_hello_1460_fragments_cleanly() {
        let mut orig = vec![0u8; 40 + 1460];
        orig[0] = 0x45;
        orig[2..4].copy_from_slice(&(1500u16).to_be_bytes());
        orig[8] = 128;
        orig[9] = 6;
        orig[24..28].copy_from_slice(&5000u32.to_be_bytes());
        orig[32] = 0x50;
        orig[40] = 0x16;
        orig[41] = 0x03;
        orig[42] = 0x01;
        orig[45] = 0x01;

        let mut seg1 = vec![0u8; 2048];
        let mut seg2 = vec![0u8; 2048];
        let (l1, l2) = fragment_tcp_packet(&orig, 20, 40, false, 2, &mut seg1, &mut seg2).unwrap();
        assert_eq!(l1, 42);
        assert_eq!(l2, 40 + 1458);
        assert_eq!(u32::from_be_bytes(seg2[24..28].try_into().unwrap()), 5002);
    }

    #[test]
    fn real_windivert_dll_compiles_all_profile_filters() {
        use std::ffi::{CStr, CString, OsStr};
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::BOOL;

        let dll_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("dist")
            .join("WinDivert.dll");
        if !dll_path.exists() {
            return;
        }
        type FnCompile = unsafe extern "C" fn(
            *const i8,
            i32,
            *mut i8,
            u32,
            *mut *const i8,
            *mut u32,
        ) -> BOOL;

        let wide: Vec<u16> = OsStr::new(&dll_path)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        unsafe {
            let m = LoadLibraryW(wide.as_ptr());
            assert!(!m.is_null(), "Failed to load dist/WinDivert.dll");
            let sym = GetProcAddress(m, c"WinDivertHelperCompileFilter".as_ptr().cast())
                .expect("WinDivertHelperCompileFilter missing");
            let compile: FnCompile =
                std::mem::transmute::<unsafe extern "system" fn() -> isize, FnCompile>(sym);

            let mut filters = vec![
                (
                    WINDIVERT_LAYER_FLOW,
                    build_flow_filter(EngineOptions {
                        profile: DpiProfile::TurkeyStandard,
                        dns_redir_enabled: true,
                        block_quic_for_targets: true,
                    })
                    .to_string(),
                ),
                (
                    WINDIVERT_LAYER_FLOW,
                    build_flow_filter(EngineOptions {
                        profile: DpiProfile::TurkeyStandard,
                        dns_redir_enabled: false,
                        block_quic_for_targets: false,
                    })
                    .to_string(),
                ),
            ];
            for profile in DpiProfile::ALL {
                for dns in [true, false] {
                    filters.push((
                        WINDIVERT_LAYER_NETWORK,
                        build_network_filter(EngineOptions {
                            profile,
                            dns_redir_enabled: dns,
                            block_quic_for_targets: true,
                        }),
                    ));
                }
            }

            for (layer, filter) in filters {
                let c = CString::new(filter.as_str()).unwrap();
                let mut err_str: *const i8 = std::ptr::null();
                let mut err_pos: u32 = 0;
                let ok = compile(
                    c.as_ptr(),
                    layer,
                    std::ptr::null_mut(),
                    0,
                    &mut err_str,
                    &mut err_pos,
                );
                let err_msg = if !err_str.is_null() {
                    CStr::from_ptr(err_str).to_string_lossy().into_owned()
                } else {
                    String::new()
                };
                assert_ne!(
                    ok, 0,
                    "WinDivert rejected filter (layer={layer}, pos={err_pos}, err='{err_msg}'): {filter}"
                );
            }
            FreeLibrary(m);
        }
    }

    #[test]
    fn activity_pulse_records_per_app_and_global_and_decays() {
        let tracker = FlowTracker::new();
        tracker.set_targets(&[r"C:\Apps\Discord.exe".to_string(), r"C:\Apps\Brave.exe".to_string()]);
        let discord_slot = tracker.target_index_for(r"c:\apps\discord.exe").unwrap();
        let discord_other = tracker.target_index_for(r"d:\other\discord.exe").unwrap();
        let brave_slot = tracker.target_index_for(r"c:\apps\brave.exe").unwrap();
        assert_eq!(discord_slot, discord_other);
        assert_ne!(discord_slot, brave_slot);

        let stats = EngineStats::default();
        assert_eq!(stats.global_pulse_intensity(), 0.0);
        assert_eq!(stats.app_pulse_at(discord_slot), 0.0);

        stats.record_pulse(FlowMatch::App(discord_slot));
        assert!(stats.global_pulse_intensity() > 0.8);
        assert!(stats.app_pulse_at(discord_slot) > 0.8);
        assert_eq!(stats.app_pulse_at(brave_slot), 0.0);

        assert_eq!(pulse_decay(1000, 0), 0.0);
        assert_eq!(pulse_decay(2000, 1000), 0.0);
        let mid = pulse_decay(1460, 1000);
        assert!(mid > 0.20 && mid < 0.30);
    }

    #[test]
    fn dns_a_query_and_response_parser_work() {
        let q = build_dns_a_query("discord.com", 0x50D1);
        assert_eq!(&q[0..2], &[0x50, 0xD1]);
        assert!(q.windows(7).any(|w| w == b"discord"));

        let mut resp = q.clone();
        resp[2] = 0x81;
        resp[3] = 0x80;
        resp[6..8].copy_from_slice(&1u16.to_be_bytes());
        resp.extend_from_slice(&[
            0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x00, 0x3C, 0x00, 0x04, 162, 159, 135,
            232,
        ]);
        let ip = parse_dns_a_response(&resp, 0x50D1).expect("should parse IPv4");
        assert_eq!(ip, Ipv4Addr::new(162, 159, 135, 232));
    }

    #[test]
    fn icmp_port_unreachable_builds_valid_v4_and_v6_packets() {
        let mut v4 = vec![0u8; 40];
        v4[0] = 0x45;
        v4[9] = 17;
        v4[12..16].copy_from_slice(&[192, 168, 1, 10]);
        v4[16..20].copy_from_slice(&[162, 159, 135, 232]);
        v4[20..22].copy_from_slice(&55555u16.to_be_bytes());
        v4[22..24].copy_from_slice(&443u16.to_be_bytes());

        let mut out = [0u8; 160];
        let len = build_icmp_port_unreachable(&v4, 20, false, &mut out).unwrap();
        assert_eq!(len, 20 + 8 + 28);
        assert_eq!(out[9], 1);
        assert_eq!(&out[12..16], &[162, 159, 135, 232]);
        assert_eq!(&out[16..20], &[192, 168, 1, 10]);
        assert_eq!(out[20], 3);
        assert_eq!(out[21], 3);
        assert_eq!(&out[28..56], &v4[..28]);

        let mut v6 = vec![0u8; 64];
        v6[0] = 0x60;
        v6[6] = 17;
        v6[8..24].copy_from_slice(&[0x20, 0x01, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        v6[24..40].copy_from_slice(&[0x26, 0x06, 0x47, 0x00, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2]);
        let len6 = build_icmp_port_unreachable(&v6, 40, true, &mut out).unwrap();
        assert_eq!(len6, 40 + 8 + 48);
        assert_eq!(out[6], 58);
        assert_eq!(out[40], 1);
        assert_eq!(out[41], 4);
        assert_eq!(&out[8..24], &v6[24..40]);
        assert_eq!(&out[24..40], &v6[8..24]);
    }
}
