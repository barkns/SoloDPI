use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;

use windows_sys::Win32::Foundation::{
    BOOL, CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, MAX_PATH,
};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Security::{
    GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, GetCurrentProcessId, OpenProcessToken,
    SetProcessWorkingSetSize,
};
use windows_sys::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_FILEMUSTEXIST, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows_sys::Win32::UI::Shell::{
    SHFILEINFOW, SHGFI_ICON, SHGFI_SMALLICON, SHGetFileInfoW, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, DestroyIcon, EnumWindows, FindWindowW, GW_OWNER, GetWindow,
    GetWindowTextLengthW, GetWindowThreadProcessId, HICON, IsIconic, IsWindowVisible,
    PostMessageW, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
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
    self_pid: u32,
}

impl ProcessScanner {
    pub fn new() -> Self {
        Self {
            pid_paths: HashMap::with_capacity(256),
            self_pid: unsafe { GetCurrentProcessId() },
        }
    }

    pub fn scan(&mut self, include_background: bool) -> Vec<AppEntry> {
        let window_pids = collect_visible_window_pids();
        let mut alive_pids: HashSet<u32> = HashSet::with_capacity(256);
        let mut by_key: HashMap<String, AppEntry> = HashMap::with_capacity(48);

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
                        alive_pids.insert(pid);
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
        self.pid_paths.retain(|pid, _| alive_pids.contains(pid));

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

/// Caches native Win32 small HICON handles per application key.
pub struct IconCache {
    icons: HashMap<String, Option<HICON>>,
}

impl IconCache {
    pub fn new() -> Self {
        Self {
            icons: HashMap::with_capacity(48),
        }
    }

    pub fn get_or_load(&mut self, key: &str, exe_path: &str) -> Option<HICON> {
        if let Some(&cached) = self.icons.get(key) {
            return cached;
        }
        let icon = load_small_hicon(exe_path);
        self.icons.insert(key.to_string(), icon);
        icon
    }
}

impl Drop for IconCache {
    fn drop(&mut self) {
        for (_, h) in self.icons.drain() {
            if let Some(hicon) = h {
                unsafe {
                    DestroyIcon(hicon);
                }
            }
        }
    }
}

fn load_small_hicon(exe_path: &str) -> Option<HICON> {
    let wide: Vec<u16> = OsStr::new(exe_path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let mut shfi: SHFILEINFOW = zeroed();
        let res = SHGetFileInfoW(
            wide.as_ptr(),
            0,
            &mut shfi,
            size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_SMALLICON,
        );
        if res != 0 && !shfi.hIcon.is_null() {
            Some(shfi.hIcon)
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
    let mut pids = HashSet::with_capacity(64);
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

/// Releases unused working-set RAM pages back to Windows when hiding to tray.
pub fn trim_working_set() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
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

pub fn pick_exe_dialog(owner: HWND) -> Option<String> {
    let mut file_buf = vec![0u16; MAX_PATH as usize * 4];
    let filter: Vec<u16> = OsStr::new("Uygulamalar (*.exe)\0*.exe\0Tüm Dosyalar (*.*)\0*.*\0\0")
        .encode_wide()
        .collect();
    let title: Vec<u16> = OsStr::new("DPI'ya Eklenecek Uygulamayı Seçin\0")
        .encode_wide()
        .collect();

    unsafe {
        let mut ofn: OPENFILENAMEW = zeroed();
        ofn.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = owner;
        ofn.lpstrFilter = filter.as_ptr();
        ofn.lpstrFile = file_buf.as_mut_ptr();
        ofn.nMaxFile = file_buf.len() as u32;
        ofn.lpstrTitle = title.as_ptr();
        ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR;

        if GetOpenFileNameW(&mut ofn) != 0 {
            let end = file_buf
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(file_buf.len());
            let path = String::from_utf16_lossy(&file_buf[..end]);
            if !path.is_empty() {
                return Some(path);
            }
        }
    }
    None
}

pub fn open_folder_in_explorer(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    let op: Vec<u16> = OsStr::new("open\0").encode_wide().collect();
    let target: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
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
