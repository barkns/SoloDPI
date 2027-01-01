use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use windows_sys::Win32::Foundation::{
    BOOL, CloseHandle, ERROR_ALREADY_EXISTS, FreeLibrary, GetLastError, HANDLE, HINSTANCE, HWND,
    LPARAM, MAX_PATH,
};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Memory::{GetProcessHeap, HeapCompact};
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, GetCurrentProcessId, OpenProcessToken,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, DestroyIcon, EnumWindows, FindWindowW, GW_OWNER, GetWindow,
    GetWindowTextLengthW, GetWindowThreadProcessId, HICON, IsIconic, IsWindowVisible,
    PostMessageW, PrivateExtractIconsW, SW_HIDE, SW_RESTORE, SW_SHOW, SetForegroundWindow,
    ShowWindow,
};

use crate::engine::flow_tracker::{normalize_path, query_process_image_exact};

#[derive(Debug, Clone)]
pub struct AppEntry {
    pub key: String,          // normalized lowercase exe path
    pub exe_path: String,     // original-case full path
    pub exe_name: String,     // e.g. "Discord.exe"
    pub display_name: String, // e.g. "Discord"
    pub process_count: usize, // number of running processes sharing this exe
    pub has_window: bool,
    pub is_pinned: bool,
    pub is_favorite: bool,
}

const IGNORED_SHELL_EXES: &[&str] = &[
    "explorer.exe",
    "textinputhost.exe",
    "applicationframehost.exe",
    "systemsettings.exe",
    "searchhost.exe",
    "searchapp.exe",
    "shellexperiencehost.exe",
    "startmenuexperiencehost.exe",
    "lockapp.exe",
    "widgets.exe",
    "widgetservice.exe",
    "nvidia overlay.exe",
    "nvcontainer.exe",
    "dwm.exe",
    "csrss.exe",
    "winlogon.exe",
    "svchost.exe",
    "conhost.exe",
    "runtimebroker.exe",
    "dllhost.exe",
    "sihost.exe",
    "ctfmon.exe",
    "taskhostw.exe",
    "fontdrvhost.exe",
    "wudfhost.exe",
    "audiodg.exe",
    "spoolsv.exe",
    "lsass.exe",
    "services.exe",
    "smss.exe",
    "registry",
    "memory compression",
    "solodpi.exe",
];

/// Caches PID-to-path mappings across refreshes to avoid repeated OpenProcess calls.
pub struct ProcessScanner {
    pid_paths: HashMap<u32, Option<String>>,
    alive_scratch: HashSet<u32>,
    self_pid: u32,
}

impl ProcessScanner {
    pub fn new() -> Self {
        Self {
            pid_paths: HashMap::new(),
            alive_scratch: HashSet::new(),
            self_pid: unsafe { GetCurrentProcessId() },
        }
    }

    /// Releases cached PID paths when hiding to tray.
    pub fn clear(&mut self) {
        self.pid_paths.clear();
        self.pid_paths.shrink_to_fit();
        self.alive_scratch.clear();
        self.alive_scratch.shrink_to_fit();
    }

    pub fn scan(&mut self, include_background: bool) -> Vec<AppEntry> {
        let window_pids = collect_visible_window_pids();
        self.alive_scratch.clear();
        let mut by_key: HashMap<String, AppEntry> = HashMap::new();

        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE {
                return Vec::new();
            }

            let mut pe: PROCESSENTRY32W = zeroed();
            pe.dwSize = size_of::<PROCESSENTRY32W>() as u32;

            if Process32FirstW(snap, &mut pe) != 0 {
                loop {
                    let pid = pe.th32ProcessID;
                    if pid > 4 && pid != self.self_pid {
                        self.alive_scratch.insert(pid);
                        let cached = self
                            .pid_paths
                            .entry(pid)
                            .or_insert_with(|| query_process_image_exact(pid));

                        if let Some(full_path) = cached.as_ref() {
                            let exe_name = Path::new(full_path)
                                .file_name()
                                .map(|s| s.to_string_lossy().to_string())
                                .unwrap_or_else(|| full_path.clone());
                            let lower_name = exe_name.to_lowercase();

                            if !IGNORED_SHELL_EXES.contains(&lower_name.as_str()) {
                                let key = normalize_path(full_path);
                                let is_win = window_pids.contains(&pid);
                                let entry = by_key.entry(key.clone()).or_insert_with(|| AppEntry {
                                    key,
                                    exe_path: full_path.clone(),
                                    display_name: friendly_name(&exe_name, full_path),
                                    exe_name,
                                    process_count: 0,
                                    has_window: false,
                                    is_pinned: false,
                                    is_favorite: false,
                                });
                                entry.process_count += 1;
                                if is_win {
                                    entry.has_window = true;
                                }
                            }
                        }
                    }
                    if Process32NextW(snap, &mut pe) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }

        // Prune exited PIDs so cache stays tiny
        let alive = &self.alive_scratch;
        self.pid_paths.retain(|pid, _| alive.contains(pid));

        let mut list: Vec<AppEntry> = by_key
            .into_values()
            .filter(|e| {
                if include_background {
                    true
                } else {
                    e.has_window || is_well_known_user_app(&e.exe_name)
                }
            })
            .collect();

        list.sort_by(|a, b| {
            b.has_window
                .cmp(&a.has_window)
                .then_with(|| a.display_name.to_lowercase().cmp(&b.display_name.to_lowercase()))
        });
        list
    }
}

/// Caches native Win32 HICON handles extracted directly via user32 `PrivateExtractIconsW`
/// without loading shell32 COM, windows.storage.dll, or system image lists.
pub struct IconCache {
    icons: HashMap<String, Option<HICON>>,
    cached_size: i32,
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            icons: HashMap::new(),
            cached_size: 0,
        }
    }

    pub fn get_or_load(&mut self, key: &str, exe_path: &str, size: i32) -> Option<HICON> {
        if self.cached_size != size {
            self.clear();
            self.cached_size = size;
        }
        if let Some(&cached) = self.icons.get(key) {
            return cached;
        }
        let icon = load_exe_hicon(exe_path, size);
        self.icons.insert(key.to_string(), icon);
        icon
    }

    /// Destroys all cached HICON handles and releases backing map memory.
    pub fn clear(&mut self) {
        for (_, h) in self.icons.drain() {
            if let Some(hicon) = h {
                unsafe {
                    DestroyIcon(hicon);
                }
            }
        }
        self.icons.shrink_to_fit();
        self.cached_size = 0;
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        self.clear();
    }
}

fn load_exe_hicon(exe_path: &str, size: i32) -> Option<HICON> {
    let wide: Vec<u16> = OsStr::new(exe_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let px = size.clamp(16, 48);
    let mut hicon: HICON = std::ptr::null_mut();
    let mut icon_id: u32 = 0;
    unsafe {
        let count = PrivateExtractIconsW(
            wide.as_ptr(),
            0,
            px,
            px,
            &mut hicon,
            &mut icon_id,
            1,
            0,
        );
        if count > 0 && count != u32::MAX && !hicon.is_null() {
            Some(hicon)
        } else {
            None
        }
    }
}

fn is_well_known_user_app(exe_name: &str) -> bool {
    matches!(
        exe_name.to_lowercase().as_str(),
        "discord.exe"
            | "discordptb.exe"
            | "discordcanary.exe"
            | "vesktop.exe"
            | "chrome.exe"
            | "brave.exe"
            | "msedge.exe"
            | "firefox.exe"
            | "opera.exe"
            | "vivaldi.exe"
            | "zen.exe"
            | "telegram.exe"
            | "spotify.exe"
            | "steam.exe"
            | "robloxplayerbeta.exe"
    )
}

pub fn friendly_name(exe_name: &str, _full_path: &str) -> String {
    match exe_name.to_lowercase().as_str() {
        "discord.exe" => return "Discord".into(),
        "discordptb.exe" => return "Discord PTB".into(),
        "discordcanary.exe" => return "Discord Canary".into(),
        "chrome.exe" => return "Google Chrome".into(),
        "msedge.exe" => return "Microsoft Edge".into(),
        "brave.exe" => return "Brave Browser".into(),
        "firefox.exe" => return "Mozilla Firefox".into(),
        "opera.exe" => return "Opera".into(),
        "vivaldi.exe" => return "Vivaldi".into(),
        "telegram.exe" => return "Telegram".into(),
        "spotify.exe" => return "Spotify".into(),
        "steam.exe" => return "Steam".into(),
        "code.exe" => return "Visual Studio Code".into(),
        "robloxplayerbeta.exe" => return "Roblox".into(),
        "whatsapp.exe" => return "WhatsApp".into(),
        "obs64.exe" => return "OBS Studio".into(),
        _ => {}
    }

    let stem = Path::new(exe_name)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| exe_name.to_string());

    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => stem,
    }
}

fn collect_visible_window_pids() -> HashSet<u32> {
    let mut pids = HashSet::with_capacity(32);
    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(hwnd) != 0
                && GetWindow(hwnd, GW_OWNER).is_null()
                && GetWindowTextLengthW(hwnd) > 0
            {
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, &mut pid);
                if pid != 0 {
                    let set = &mut *(lparam as *mut HashSet<u32>);
                    set.insert(pid);
                }
            }
            1
        }
    }

    unsafe {
        EnumWindows(Some(enum_cb), (&mut pids as *mut HashSet<u32>) as LPARAM);
    }
    pids
}

/// Checks if the current process is running with Administrator privileges.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation: TOKEN_ELEVATION = zeroed();
        let mut ret_len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut _,
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Acquires a single-instance mutex. If SoloDPI is already running (even hidden in tray),
/// wakes its exact window by unique Win32 window class name and returns None.
pub fn acquire_single_instance(main_class: &str, wake_msg: u32) -> Option<HANDLE> {
    let mutex_name: Vec<u16> = OsStr::new("Local\\SoloDPI_SingleInstance_v1\0")
        .encode_wide()
        .collect();
    unsafe {
        let handle = CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr());
        if handle.is_null() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            CloseHandle(handle);
            let cls: Vec<u16> = OsStr::new(main_class)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let existing = FindWindowW(cls.as_ptr(), std::ptr::null());
            if !existing.is_null() {
                PostMessageW(existing, wake_msg, 0, 0);
            }
            return None;
        }
        Some(handle)
    }
}

/// Compacts the Win32 process heap and trims inactive pages from the working set.
pub fn trim_working_set() {
    unsafe {
        let heap = GetProcessHeap();
        if !heap.is_null() {
            let _ = HeapCompact(heap, 0);
        }
        let _ = K32EmptyWorkingSet(GetCurrentProcess());
    }
}

/// Applies dark title bar and border attributes via DWM on Windows 10/11.
pub fn apply_dark_titlebar(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, 20, &dark as *const _ as *const _, 4);
        let caption_color: u32 = 0x000A0A0A; // #0A0A0A
        let _ = DwmSetWindowAttribute(hwnd, 35, &caption_color as *const _ as *const _, 4);
        let border_color: u32 = 0x001F1F1F; // #1F1F1F
        let _ = DwmSetWindowAttribute(hwnd, 34, &border_color as *const _ as *const _, 4);
        let text_color: u32 = 0x00CCCCCC; // #CCCCCC
        let _ = DwmSetWindowAttribute(hwnd, 36, &text_color as *const _ as *const _, 4);
    }
}

pub fn restore_window(hwnd: HWND) {
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            BringWindowToTop(hwnd);
            SetForegroundWindow(hwnd);
        }
    }
}

pub fn hide_window(hwnd: HWND) {
    if !hwnd.is_null() {
        unsafe {
            ShowWindow(hwnd, SW_HIDE);
        }
    }
}

#[repr(C)]
struct OpenFileNameW {
    l_struct_size: u32,
    hwnd_owner: HWND,
    h_instance: HINSTANCE,
    lpstr_filter: *const u16,
    lpstr_custom_filter: *mut u16,
    n_max_cust_filter: u32,
    n_filter_index: u32,
    lpstr_file: *mut u16,
    n_max_file: u32,
    lpstr_file_title: *mut u16,
    n_max_file_title: u32,
    lpstr_initial_dir: *const u16,
    lpstr_title: *const u16,
    flags: u32,
    n_file_offset: u16,
    n_file_extension: u16,
    lpstr_def_ext: *const u16,
    l_cust_data: isize,
    lpfn_hook: usize,
    lp_template_name: *const u16,
    pv_reserved: *mut core::ffi::c_void,
    dw_reserved: u32,
    flags_ex: u32,
}

const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;

/// Loads comdlg32.dll strictly on demand so comdlg32/comctl32/ole32 are never loaded at startup.
pub fn pick_exe_dialog(owner: HWND) -> Option<String> {
    type FnGetOpenFileNameW = unsafe extern "system" fn(*mut OpenFileNameW) -> BOOL;

    let dll: Vec<u16> = OsStr::new("comdlg32.dll\0").encode_wide().collect();
    let module = unsafe { LoadLibraryW(dll.as_ptr()) };
    if module.is_null() {
        return None;
    }

    let result = unsafe {
        let mut selected = None;
        if let Some(sym) = GetProcAddress(module, c"GetOpenFileNameW".as_ptr().cast()) {
            let get_open_file_name: FnGetOpenFileNameW =
                std::mem::transmute::<unsafe extern "system" fn() -> isize, FnGetOpenFileNameW>(
                    sym,
                );
            let mut file_buf = vec![0u16; MAX_PATH as usize * 4];
            let filter: Vec<u16> =
                OsStr::new("Uygulamalar (*.exe)\0*.exe\0Tüm Dosyalar (*.*)\0*.*\0\0")
                    .encode_wide()
                    .collect();
            let title: Vec<u16> = OsStr::new("DPI'ya Eklenecek Uygulamayı Seçin\0")
                .encode_wide()
                .collect();

            let mut ofn: OpenFileNameW = zeroed();
            ofn.l_struct_size = size_of::<OpenFileNameW>() as u32;
            ofn.hwnd_owner = owner;
            ofn.lpstr_filter = filter.as_ptr();
            ofn.lpstr_file = file_buf.as_mut_ptr();
            ofn.n_max_file = file_buf.len() as u32;
            ofn.lpstr_title = title.as_ptr();
            ofn.flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

            if get_open_file_name(&mut ofn) != 0 {
                let end = file_buf
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(file_buf.len());
                let path = String::from_utf16_lossy(&file_buf[..end]);
                if !path.is_empty() {
                    selected = Some(path);
                }
            }
        }
        FreeLibrary(module);
        selected
    };
    trim_working_set();
    result
}

pub fn open_folder_in_explorer(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    let _ = Command::new("explorer.exe")
        .arg(path)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const AUTOSTART_TASK_NAME: &str = "SoloDPI";

pub fn is_windows_autostart_enabled() -> bool {
    Command::new("schtasks.exe")
        .args(["/Query", "/TN", AUTOSTART_TASK_NAME])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn set_windows_autostart(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe =
            std::env::current_exe().map_err(|e| format!("Uygulama yolu okunamadı: {e}"))?;
        let task_cmd = format!("\"{}\" --silent", exe.display());
        let output = Command::new("schtasks.exe")
            .args([
                "/Create",
                "/TN",
                AUTOSTART_TASK_NAME,
                "/TR",
                &task_cmd,
                "/SC",
                "ONLOGON",
                "/RL",
                "HIGHEST",
                "/F",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Görev Zamanlayıcı çalıştırılamadı: {e}"))?;
        if output.status.success() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(format!(
                "Başlangıç görevi oluşturulamadı (Yönetici izni gerekli): {err}"
            ))
        }
    } else {
        let output = Command::new("schtasks.exe")
            .args(["/Delete", "/TN", AUTOSTART_TASK_NAME, "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Görev Zamanlayıcı çalıştırılamadı: {e}"))?;
        if output.status.success() || !is_windows_autostart_enabled() {
            Ok(())
        } else {
            let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(format!("Başlangıç görevi kaldırılamadı: {err}"))
        }
    }
}
