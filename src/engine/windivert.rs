use std::ffi::{CString, OsStr};
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{
    BOOL, FreeLibrary, GetLastError, HANDLE, HMODULE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

// WinDivert 2.2 Layer enum values
pub const WINDIVERT_LAYER_NETWORK: i32 = 0;
pub const WINDIVERT_LAYER_FLOW: i32 = 2;

// WinDivert 2.2 Event enum values
pub const WINDIVERT_EVENT_FLOW_ESTABLISHED: u8 = 1;
pub const WINDIVERT_EVENT_FLOW_DELETED: u8 = 2;

// WinDivert 2.2 Flags
pub const WINDIVERT_FLAG_SNIFF: u64 = 0x0001;
pub const WINDIVERT_FLAG_RECV_ONLY: u64 = 0x0004;

// WinDivert 2.2 Shutdown modes
pub const WINDIVERT_SHUTDOWN_BOTH: i32 = 0x3;

// WinDivert 2.2 Params
pub const WINDIVERT_PARAM_QUEUE_LENGTH: i32 = 0;
pub const WINDIVERT_PARAM_QUEUE_TIME: i32 = 1;
pub const WINDIVERT_PARAM_QUEUE_SIZE: i32 = 2;

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct WinDivertDataNetwork {
    pub if_idx: u32,
    pub sub_if_idx: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct WinDivertDataFlow {
    pub endpoint_id: u64,
    pub parent_endpoint_id: u64,
    pub process_id: u32,
    pub local_addr: [u32; 4],
    pub remote_addr: [u32; 4],
    pub local_port: u16,
    pub remote_port: u16,
    pub protocol: u8,
    pub _pad: [u8; 7],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union WinDivertAddressUnion {
    pub network: WinDivertDataNetwork,
    pub flow: WinDivertDataFlow,
    pub raw: [u8; 64],
}

impl Default for WinDivertAddressUnion {
    fn default() -> Self {
        Self { raw: [0u8; 64] }
    }
}

/// Exact 80-byte WinDivert 2.2 WINDIVERT_ADDRESS layout.
#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct WinDivertAddress {
    pub timestamp: i64,
    /// Bits 0..8: Layer, 8..16: Event, 16: Sniffed, 17: Outbound,
    /// 18: Loopback, 19: Impostor, 20: IPv6, 21: IPChecksum,
    /// 22: TCPChecksum, 23: UDPChecksum, 24..32: Reserved1
    pub flags: u32,
    pub reserved2: u32,
    pub data: WinDivertAddressUnion,
}

const _: () = assert!(size_of::<WinDivertDataFlow>() == 64);
const _: () = assert!(size_of::<WinDivertAddress>() == 80);

impl WinDivertAddress {
    #[inline]
    pub fn event(&self) -> u8 {
        ((self.flags >> 8) & 0xFF) as u8
    }

    #[inline]
    pub fn outbound(&self) -> bool {
        (self.flags & (1 << 17)) != 0
    }

    #[inline]
    pub fn set_outbound(&mut self, outbound: bool) {
        if outbound {
            self.flags |= 1 << 17;
        } else {
            self.flags &= !(1 << 17);
        }
    }

    #[inline]
    pub fn clear_checksum_flags(&mut self) {
        // Clear IPChecksum (21), TCPChecksum (22), UDPChecksum (23)
        self.flags &= !((1 << 21) | (1 << 22) | (1 << 23));
    }
}

type FnWinDivertOpen = unsafe extern "C" fn(*const i8, i32, i16, u64) -> HANDLE;
type FnWinDivertRecv =
    unsafe extern "C" fn(HANDLE, *mut u8, u32, *mut u32, *mut WinDivertAddress) -> BOOL;
type FnWinDivertSend =
    unsafe extern "C" fn(HANDLE, *const u8, u32, *mut u32, *const WinDivertAddress) -> BOOL;
type FnWinDivertShutdown = unsafe extern "C" fn(HANDLE, i32) -> BOOL;
type FnWinDivertClose = unsafe extern "C" fn(HANDLE) -> BOOL;
type FnWinDivertSetParam = unsafe extern "C" fn(HANDLE, i32, u64) -> BOOL;
type FnWinDivertHelperCalcChecksums =
    unsafe extern "C" fn(*mut u8, u32, *mut WinDivertAddress, u64) -> BOOL;

pub struct WinDivertApi {
    module: HMODULE,
    loaded_from: PathBuf,
    open_fn: FnWinDivertOpen,
    recv_fn: FnWinDivertRecv,
    send_fn: FnWinDivertSend,
    shutdown_fn: FnWinDivertShutdown,
    close_fn: FnWinDivertClose,
    set_param_fn: FnWinDivertSetParam,
    calc_checksums_fn: FnWinDivertHelperCalcChecksums,
}

unsafe impl Send for WinDivertApi {}
unsafe impl Sync for WinDivertApi {}

impl WinDivertApi {
    pub fn load() -> Result<Self, String> {
        let candidates = candidate_dll_paths();
        let mut first_candidate_err = None;

        for path in &candidates {
            if !path.exists() {
                continue;
            }
            let wide: Vec<u16> = OsStr::new(path)
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            let module = unsafe { LoadLibraryW(wide.as_ptr()) };
            if !module.is_null() {
                return unsafe { Self::bind_symbols(module, path.clone()) };
            }
            if first_candidate_err.is_none() {
                first_candidate_err = Some(unsafe { GetLastError() });
            }
        }

        // Fallback to standard DLL search path
        let fallback: Vec<u16> = OsStr::new("WinDivert.dll")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let module = unsafe { LoadLibraryW(fallback.as_ptr()) };
        if !module.is_null() {
            return unsafe { Self::bind_symbols(module, PathBuf::from("WinDivert.dll")) };
        }
        let last_err = first_candidate_err.unwrap_or_else(|| unsafe { GetLastError() });

        Err(format!(
            "WinDivert.dll yüklenemedi (Hata kodu: {last_err}). WinDivert.dll ve WinDivert64.sys dosyalarının SoloDPI.exe ile aynı klasörde olduğundan ve antivirüs tarafından silinmediğinden emin olun."
        ))
    }

    unsafe fn bind_symbols(module: HMODULE, loaded_from: PathBuf) -> Result<Self, String> {
        macro_rules! load_sym {
            ($name:literal, $ty:ty) => {{
                let ptr = unsafe { GetProcAddress(module, concat!($name, "\0").as_ptr()) };
                match ptr {
                    Some(f) => unsafe {
                        std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(f)
                    },
                    None => {
                        unsafe { FreeLibrary(module) };
                        return Err(format!(
                            "WinDivert.dll içinde '{}' fonksiyonu bulunamadı (WinDivert 2.2 gerekli).",
                            $name
                        ));
                    }
                }
            }};
        }

        Ok(Self {
            module,
            loaded_from,
            open_fn: load_sym!("WinDivertOpen", FnWinDivertOpen),
            recv_fn: load_sym!("WinDivertRecv", FnWinDivertRecv),
            send_fn: load_sym!("WinDivertSend", FnWinDivertSend),
            shutdown_fn: load_sym!("WinDivertShutdown", FnWinDivertShutdown),
            close_fn: load_sym!("WinDivertClose", FnWinDivertClose),
            set_param_fn: load_sym!("WinDivertSetParam", FnWinDivertSetParam),
            calc_checksums_fn: load_sym!(
                "WinDivertHelperCalcChecksums",
                FnWinDivertHelperCalcChecksums
            ),
        })
    }

    pub fn loaded_from(&self) -> &Path {
        &self.loaded_from
    }

    pub fn open(
        &self,
        filter: &str,
        layer: i32,
        priority: i16,
        flags: u64,
    ) -> Result<HANDLE, String> {
        let c_filter = CString::new(filter).map_err(|_| "Geçersiz WinDivert filtresi".to_string())?;
        let handle = unsafe { (self.open_fn)(c_filter.as_ptr(), layer, priority, flags) };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            let err = unsafe { GetLastError() };
            let hint = match err {
                5 => "Yönetici yetkisi gerekiyor (Sağ tık → Yönetici olarak çalıştır).",
                2 | 3 => "WinDivert64.sys sürücü dosyası bulunamadı.",
                577 => "Sürücü imza doğrulaması başarısız oldu.",
                1275 => "Sürücü Windows Güvenlik/Antivirüs tarafından engellendi.",
                87 => "Geçersiz WinDivert filtre ifadesi veya sürücü sürüm uyumsuzluğu.",
                _ => "Sürücü başlatılamadı.",
            };
            return Err(format!("WinDivertOpen hatası (Kod {err}): {hint}"));
        }
        Ok(handle)
    }

    #[inline]
    pub fn set_param(&self, handle: HANDLE, param: i32, value: u64) {
        unsafe {
            let _ = (self.set_param_fn)(handle, param, value);
        }
    }

    #[inline]
    pub fn recv(
        &self,
        handle: HANDLE,
        buf: &mut [u8],
        addr: &mut WinDivertAddress,
    ) -> Result<usize, u32> {
        let mut recv_len = 0u32;
        let ok = unsafe {
            (self.recv_fn)(
                handle,
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut recv_len,
                addr,
            )
        };
        if ok != 0 {
            Ok(recv_len as usize)
        } else {
            Err(unsafe { GetLastError() })
        }
    }

    #[inline]
    pub fn recv_event(&self, handle: HANDLE, addr: &mut WinDivertAddress) -> Result<(), u32> {
        let ok = unsafe {
            (self.recv_fn)(
                handle,
                std::ptr::null_mut(),
                0,
                std::ptr::null_mut(),
                addr,
            )
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(unsafe { GetLastError() })
        }
    }

    #[inline]
    pub fn send(
        &self,
        handle: HANDLE,
        packet: &[u8],
        addr: &WinDivertAddress,
    ) -> Result<usize, u32> {
        let mut send_len = 0u32;
        let ok = unsafe {
            (self.send_fn)(
                handle,
                packet.as_ptr(),
                packet.len() as u32,
                &mut send_len,
                addr,
            )
        };
        if ok != 0 {
            Ok(send_len as usize)
        } else {
            Err(unsafe { GetLastError() })
        }
    }

    #[inline]
    pub fn calc_checksums(&self, packet: &mut [u8], addr: &mut WinDivertAddress, flags: u64) {
        unsafe {
            let _ = (self.calc_checksums_fn)(packet.as_mut_ptr(), packet.len() as u32, addr, flags);
        }
    }

    pub fn shutdown(&self, handle: HANDLE) {
        if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
            unsafe {
                let _ = (self.shutdown_fn)(handle, WINDIVERT_SHUTDOWN_BOTH);
            }
        }
    }

    pub fn close(&self, handle: HANDLE) {
        if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
            unsafe {
                let _ = (self.close_fn)(handle);
            }
        }
    }
}

impl Drop for WinDivertApi {
    fn drop(&mut self) {
        if !self.module.is_null() {
            unsafe {
                FreeLibrary(self.module);
            }
        }
    }
}

fn candidate_dll_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        paths.push(dir.join("WinDivert.dll"));
        paths.push(dir.join("x86_64").join("WinDivert.dll"));
    }
    if let Ok(cwd) = std::env::current_dir() {
        paths.push(cwd.join("WinDivert.dll"));
        paths.push(cwd.join("x86_64").join("WinDivert.dll"));
    }
    paths
}
