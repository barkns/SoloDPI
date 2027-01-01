use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CLEARTYPE_QUALITY,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreateSolidBrush, DIB_RGB_COLORS,
    DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    DeleteDC, DeleteObject, DrawTextW, EndPaint, FW_MEDIUM, FW_NORMAL, FW_SEMIBOLD, GdiFlush,
    HBITMAP, HBRUSH, HDC, HFONT, IntersectClipRect, InvalidateRect, PAINTSTRUCT, RestoreDC,
    SRCCOPY, SaveDC, SelectObject, SetBkColor, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, AppendMenuW, CW_USEDEFAULT, CreatePopupMenu, CreateWindowExW, DI_NORMAL,
    DefWindowProcW, DestroyMenu, DestroyWindow, DispatchMessageW, DrawIconEx, ES_AUTOHSCROLL,
    GWLP_USERDATA, GetClientRect, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowTextLengthW, GetWindowTextW, HICON, IDC_ARROW, IDC_HAND, IDI_APPLICATION,
    IsWindowVisible, KillTimer,
    LoadCursorW, LoadIconW, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, MINMAXINFO, MSG,
    MoveWindow, PostMessageW, PostQuitMessage, RegisterClassW, SIZE_MINIMIZED, SM_CXSCREEN,
    SM_CYSCREEN, SW_HIDE, SW_SHOW, SendMessageW, SetCursor, SetForegroundWindow, SetTimer,
    SetWindowLongPtrW, ShowWindow, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, TranslateMessage, WM_ACTIVATE, WM_APP, WM_CLOSE, WM_COMMAND,
    WM_CTLCOLOREDIT, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_GETMINMAXINFO,
    WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NULL, WM_PAINT,
    WM_RBUTTONUP, WM_SETCURSOR, WM_SETFONT, WM_SIZE, WM_TIMER, WNDCLASSW, WS_CHILD,
    WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use crate::config::{AppConfig, DpiProfile, PinnedApp};
use crate::engine::dpi::{DpiEngine, EngineOptions, ReachabilityResult};
use crate::engine::flow_tracker::normalize_path;
use crate::logger::{AppLogger, LogLevel};
use crate::windows_apps::{
    AppEntry, IconCache, ProcessScanner, apply_dark_titlebar, friendly_name, hide_window,
    is_elevated, is_windows_autostart_enabled, open_folder_in_explorer, pick_exe_dialog,
    restore_window, set_windows_autostart, trim_working_set,
};

pub const MAIN_WINDOW_CLASS: &str = "SoloDPI_MainWindowClass";
pub const APP_TITLE: &str = "SoloDPI";

const WM_TRAY_ICON: u32 = WM_APP + 10;
pub const WM_TRAY_SHOW_MAIN: u32 = WM_APP + 13;
const WM_TEST_DONE: u32 = WM_APP + 14;
const WM_ENGINE_PULSE: u32 = WM_APP + 15;

const TIMER_ANIM: usize = 1;
const TIMER_SCAN: usize = 2;
const TIMER_IDLE_TRIM: usize = 4;

const ID_SEARCH_EDIT: usize = 2001;
const EN_CHANGE: u32 = 0x0300;
const EM_SETCUEBANNER: u32 = 0x1501;
const WM_MOUSELEAVE: u32 = 0x02A3;

const TRAY_CMD_OPEN: usize = 1001;
const TRAY_CMD_GLOBAL: usize = 1002;
const TRAY_CMD_STOP: usize = 1003;
const TRAY_CMD_QUIT: usize = 1004;

// Achromatic monochrome palette
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Rgb(u8, u8, u8);

impl Rgb {
    #[inline]
    fn to_bgra(self) -> u32 {
        0xFF00_0000 | ((self.0 as u32) << 16) | ((self.1 as u32) << 8) | (self.2 as u32)
    }

    #[inline]
    fn to_colorref(self) -> COLORREF {
        ((self.2 as u32) << 16) | ((self.1 as u32) << 8) | (self.0 as u32)
    }
}

#[inline]
fn lerp_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 { (x as f32 + (y as f32 - x as f32) * t).round() as u8 };
    Rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

const BG_CANVAS: Rgb = Rgb(10, 10, 10);
const BG_BAND: Rgb = Rgb(15, 15, 15);
const BG_ROW_ACTIVE: Rgb = Rgb(19, 19, 19);
const BG_ROW_HOVER: Rgb = Rgb(27, 27, 27);
const BG_ROW_ACTIVE_HOVER: Rgb = Rgb(35, 35, 35);

const HAIRLINE: Rgb = Rgb(27, 27, 27);
const HAIRLINE_SOFT: Rgb = Rgb(21, 21, 21);

const TEXT_BRIGHT: Rgb = Rgb(238, 238, 238);
const TEXT_MAIN: Rgb = Rgb(214, 214, 214);
const TEXT_DIM: Rgb = Rgb(138, 138, 138);
const TEXT_FAINT: Rgb = Rgb(84, 84, 84);
const ACCENT_WHITE: Rgb = Rgb(232, 232, 232);

const SW_OFF_TRACK: Rgb = Rgb(29, 29, 29);
const SW_OFF_BORDER: Rgb = Rgb(48, 48, 48);
const SW_OFF_THUMB: Rgb = Rgb(112, 112, 112);

#[derive(Copy, Clone, PartialEq, Eq)]
enum ActiveTab {
    Apps,
    Status,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
enum HitId {
    NavApps,
    NavStatus,
    GlobalStrip,
    ActAdd,
    ActRefresh,
    AppRow(usize),
    AppFav(usize),
    AppUnpin(usize),
    TelCell(usize),
    ProfileBtn(usize),
    SetAutoAttach,
    SetAutostart,
    SetDns,
    SetQuic,
    SetTray,
    ActTest,
    ActLogs,
    ActStop,
    ActQuit,
    FooterBg,
}

#[derive(Copy, Clone)]
struct HitZone {
    id: HitId,
    rect: RectI,
    clickable: bool,
}

#[derive(Copy, Clone, Default)]
struct RectI {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl RectI {
    fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    #[inline]
    fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }

    #[inline]
    fn right(&self) -> i32 {
        self.x + self.w
    }

    #[inline]
    fn bottom(&self) -> i32 {
        self.y + self.h
    }

    #[inline]
    fn to_win_rect(self) -> RECT {
        RECT {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }

    #[inline]
    fn intersect(self, other: RectI) -> Option<RectI> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        if x1 > x0 && y1 > y0 {
            Some(RectI::new(x0, y0, x1 - x0, y1 - y0))
        } else {
            None
        }
    }
}

/// 32-bit DIBSection backbuffer paired with a ClearType GDI device context.
struct DibCanvas {
    hdc: HDC,
    hbmp: HBITMAP,
    pixels: *mut u32,
    width: i32,
    height: i32,
    clip: RectI,
    saved_dc: i32,
    gdi_dirty: bool,
}

impl DibCanvas {
    fn empty() -> Self {
        Self {
            hdc: std::ptr::null_mut(),
            hbmp: std::ptr::null_mut(),
            pixels: std::ptr::null_mut(),
            width: 0,
            height: 0,
            clip: RectI::default(),
            saved_dc: 0,
            gdi_dirty: false,
        }
    }

    fn ensure(&mut self, ref_dc: HDC, w: i32, h: i32) -> bool {
        if w <= 0 || h <= 0 {
            return false;
        }
        if self.width == w && self.height == h && !self.hdc.is_null() && !self.pixels.is_null() {
            self.clip = RectI::new(0, 0, w, h);
            return true;
        }
        self.release();

        unsafe {
            let mem_dc = CreateCompatibleDC(ref_dc);
            if mem_dc.is_null() {
                return false;
            }
            let mut bmi: BITMAPINFO = zeroed();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let hbmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if hbmp.is_null() || bits.is_null() {
                DeleteDC(mem_dc);
                return false;
            }
            SelectObject(mem_dc, hbmp as _);
            SetBkMode(mem_dc, TRANSPARENT as i32);

            self.hdc = mem_dc;
            self.hbmp = hbmp;
            self.pixels = bits as *mut u32;
            self.width = w;
            self.height = h;
            self.clip = RectI::new(0, 0, w, h);
            self.saved_dc = 0;
            self.gdi_dirty = false;
            true
        }
    }

    fn release(&mut self) {
        unsafe {
            if !self.hbmp.is_null() {
                DeleteObject(self.hbmp as _);
                self.hbmp = std::ptr::null_mut();
            }
            if !self.hdc.is_null() {
                DeleteDC(self.hdc);
                self.hdc = std::ptr::null_mut();
            }
        }
        self.pixels = std::ptr::null_mut();
        self.width = 0;
        self.height = 0;
        self.clip = RectI::default();
        self.saved_dc = 0;
        self.gdi_dirty = false;
    }

    fn push_clip(&mut self, r: RectI) {
        let clamped = RectI::new(0, 0, self.width, self.height)
            .intersect(r)
            .unwrap_or_default();
        self.clip = clamped;
        if !self.hdc.is_null() {
            unsafe {
                self.saved_dc = SaveDC(self.hdc);
                IntersectClipRect(
                    self.hdc,
                    clamped.x,
                    clamped.y,
                    clamped.right(),
                    clamped.bottom(),
                );
            }
        }
    }

    fn pop_clip(&mut self) {
        if !self.hdc.is_null() && self.saved_dc != 0 {
            unsafe {
                RestoreDC(self.hdc, self.saved_dc);
            }
            self.saved_dc = 0;
        }
        self.clip = RectI::new(0, 0, self.width, self.height);
    }

    #[inline]
    fn slice_mut(&mut self) -> &mut [u32] {
        if self.pixels.is_null() || self.width <= 0 || self.height <= 0 {
            return &mut [];
        }
        if self.gdi_dirty {
            unsafe {
                GdiFlush();
            }
            self.gdi_dirty = false;
        }
        unsafe { std::slice::from_raw_parts_mut(self.pixels, (self.width * self.height) as usize) }
    }

    fn fill_rect(&mut self, r: RectI, col: Rgb) {
        let x0 = r.x.max(self.clip.x);
        let y0 = r.y.max(self.clip.y);
        let x1 = r.right().min(self.clip.right());
        let y1 = r.bottom().min(self.clip.bottom());
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = self.width as usize;
        let px = col.to_bgra();
        let buf = self.slice_mut();
        for y in y0..y1 {
            let row = (y as usize) * w;
            buf[row + x0 as usize..row + x1 as usize].fill(px);
        }
    }

    fn fill_rect_alpha(&mut self, r: RectI, col: Rgb, alpha: f32) {
        if alpha <= 0.004 {
            return;
        }
        if alpha >= 0.996 {
            self.fill_rect(r, col);
            return;
        }
        let x0 = r.x.max(self.clip.x);
        let y0 = r.y.max(self.clip.y);
        let x1 = r.right().min(self.clip.right());
        let y1 = r.bottom().min(self.clip.bottom());
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = self.width as usize;
        let buf = self.slice_mut();
        for y in y0..y1 {
            let row = (y as usize) * w;
            for x in x0..x1 {
                let idx = row + x as usize;
                buf[idx] = blend_bgra(buf[idx], col, alpha);
            }
        }
    }

    fn hline(&mut self, x0: i32, x1: i32, y: i32, col: Rgb) {
        self.fill_rect(RectI::new(x0, y, x1 - x0, 1), col);
    }

    fn vline(&mut self, x: i32, y0: i32, y1: i32, col: Rgb) {
        self.fill_rect(RectI::new(x, y0, 1, y1 - y0), col);
    }

    /// Anti-aliased rounded rectangle (with optional 1px crisp border) via exact box SDF.
    fn draw_rounded_box(&mut self, r: RectI, radius: f32, fill: Rgb, border: Option<Rgb>) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let x0 = (r.x - 1).max(self.clip.x);
        let y0 = (r.y - 1).max(self.clip.y);
        let x1 = (r.right() + 1).min(self.clip.right());
        let y1 = (r.bottom() + 1).min(self.clip.bottom());
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let cx = r.x as f32 + r.w as f32 * 0.5;
        let cy = r.y as f32 + r.h as f32 * 0.5;
        let rad = radius.min(r.w as f32 * 0.5).min(r.h as f32 * 0.5);
        let hx = (r.w as f32 * 0.5 - rad).max(0.0);
        let hy = (r.h as f32 * 0.5 - rad).max(0.0);
        let w = self.width as usize;
        let buf = self.slice_mut();

        for y in y0..y1 {
            let py = (y as f32 + 0.5 - cy).abs() - hy;
            let row = (y as usize) * w;
            for x in x0..x1 {
                let px = (x as f32 + 0.5 - cx).abs() - hx;
                let ox = px.max(0.0);
                let oy = py.max(0.0);
                let sd = (ox * ox + oy * oy).sqrt() + px.max(py).min(0.0) - rad;
                let outer_cov = (0.5 - sd).clamp(0.0, 1.0);
                if outer_cov <= 0.0 {
                    continue;
                }
                let idx = row + x as usize;
                if let Some(bcol) = border {
                    let inner_cov = (-0.5 - sd).clamp(0.0, 1.0);
                    let border_cov = (outer_cov - inner_cov).clamp(0.0, 1.0);
                    if inner_cov > 0.0 {
                        buf[idx] = blend_bgra(buf[idx], fill, inner_cov);
                    }
                    if border_cov > 0.0 {
                        buf[idx] = blend_bgra(buf[idx], bcol, border_cov);
                    }
                } else {
                    buf[idx] = blend_bgra(buf[idx], fill, outer_cov);
                }
            }
        }
    }

    fn draw_aa_circle(&mut self, cx: f32, cy: f32, radius: f32, col: Rgb, opacity: f32) {
        if opacity <= 0.004 || radius <= 0.1 {
            return;
        }
        let x0 = ((cx - radius - 1.5).floor() as i32).max(self.clip.x);
        let y0 = ((cy - radius - 1.5).floor() as i32).max(self.clip.y);
        let x1 = ((cx + radius + 1.5).ceil() as i32).min(self.clip.right());
        let y1 = ((cy + radius + 1.5).ceil() as i32).min(self.clip.bottom());
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = self.width as usize;
        let buf = self.slice_mut();
        for y in y0..y1 {
            let dy = (y as f32 + 0.5) - cy;
            let row = (y as usize) * w;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5) - cx;
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = (radius - dist + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let idx = row + x as usize;
                    buf[idx] = blend_bgra(buf[idx], col, cov * opacity);
                }
            }
        }
    }

    fn draw_aa_ring(&mut self, cx: f32, cy: f32, radius: f32, thickness: f32, col: Rgb, opacity: f32) {
        let half_t = thickness * 0.5;
        let bound = radius + half_t + 1.5;
        let x0 = ((cx - bound).floor() as i32).max(self.clip.x);
        let y0 = ((cy - bound).floor() as i32).max(self.clip.y);
        let x1 = ((cx + bound).ceil() as i32).min(self.clip.right());
        let y1 = ((cy + bound).ceil() as i32).min(self.clip.bottom());
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = self.width as usize;
        let buf = self.slice_mut();
        for y in y0..y1 {
            let dy = (y as f32 + 0.5) - cy;
            let row = (y as usize) * w;
            for x in x0..x1 {
                let dx = (x as f32 + 0.5) - cx;
                let dist = ((dx * dx + dy * dy).sqrt() - radius).abs();
                let cov = (half_t - dist + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let idx = row + x as usize;
                    buf[idx] = blend_bgra(buf[idx], col, cov * opacity);
                }
            }
        }
    }

    fn draw_aa_segment(
        &mut self,
        p0: (f32, f32),
        p1: (f32, f32),
        half_t: f32,
        col: Rgb,
        opacity: f32,
    ) {
        let (x0, y0) = p0;
        let (x1, y1) = p1;
        let min_x = (x0.min(x1) - half_t - 1.5).floor() as i32;
        let min_y = (y0.min(y1) - half_t - 1.5).floor() as i32;
        let max_x = (x0.max(x1) + half_t + 1.5).ceil() as i32;
        let max_y = (y0.max(y1) + half_t + 1.5).ceil() as i32;
        let ix0 = min_x.max(self.clip.x);
        let iy0 = min_y.max(self.clip.y);
        let ix1 = max_x.min(self.clip.right());
        let iy1 = max_y.min(self.clip.bottom());
        if ix0 >= ix1 || iy0 >= iy1 {
            return;
        }

        let vx = x1 - x0;
        let vy = y1 - y0;
        let len_sq = (vx * vx + vy * vy).max(0.0001);
        let w = self.width as usize;
        let buf = self.slice_mut();

        for y in iy0..iy1 {
            let py = y as f32 + 0.5;
            let row = (y as usize) * w;
            for x in ix0..ix1 {
                let px = x as f32 + 0.5;
                let t = (((px - x0) * vx + (py - y0) * vy) / len_sq).clamp(0.0, 1.0);
                let dx = px - (x0 + t * vx);
                let dy = py - (y0 + t * vy);
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = (half_t - dist + 0.5).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let idx = row + x as usize;
                    buf[idx] = blend_bgra(buf[idx], col, cov * opacity);
                }
            }
        }
    }

    /// Crisp 5-point vector star rendered directly with subpixel SDF anti-aliasing.
    fn draw_star(&mut self, cx: f32, cy: f32, outer_r: f32, filled: bool, col: Rgb, opacity: f32) {
        if opacity <= 0.004 {
            return;
        }
        let inner_r = outer_r * 0.44;
        let mut pts = [(0.0f32, 0.0f32); 10];
        for (i, pt) in pts.iter_mut().enumerate() {
            let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
            let r = if i % 2 == 0 { outer_r } else { inner_r };
            *pt = (cx + r * angle.cos(), cy + r * angle.sin());
        }

        if !filled {
            for i in 0..10 {
                self.draw_aa_segment(pts[i], pts[(i + 1) % 10], 0.6, col, opacity);
            }
            return;
        }

        let bound = outer_r + 1.5;
        let x0 = ((cx - bound).floor() as i32).max(self.clip.x);
        let y0 = ((cy - bound).floor() as i32).max(self.clip.y);
        let x1 = ((cx + bound).ceil() as i32).min(self.clip.right());
        let y1 = ((cy + bound).ceil() as i32).min(self.clip.bottom());
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let w = self.width as usize;
        let buf = self.slice_mut();

        for y in y0..y1 {
            let py = y as f32 + 0.5;
            let row = (y as usize) * w;
            for x in x0..x1 {
                let px = x as f32 + 0.5;
                let inside = point_in_poly10(px, py, &pts);
                let mut min_d = f32::MAX;
                for i in 0..10 {
                    let (ax, ay) = pts[i];
                    let (bx, by) = pts[(i + 1) % 10];
                    let d = dist_to_seg(px, py, ax, ay, bx, by);
                    if d < min_d {
                        min_d = d;
                    }
                }
                let sd = if inside { -min_d } else { min_d };
                let cov = (0.5 - sd).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let idx = row + x as usize;
                    buf[idx] = blend_bgra(buf[idx], col, cov * opacity);
                }
            }
        }
    }

    fn draw_pulse_dot(&mut self, cx: f32, cy: f32, scale: f32, active: bool, pulse: f32) {
        let p = pulse.clamp(0.0, 1.0);
        if active && p > 0.02 {
            let halo_r = (3.2 + 4.8 * (1.0 - p * 0.45)) * scale;
            self.draw_aa_circle(cx, cy, halo_r, Rgb(240, 240, 240), p * 0.25);
        }
        let core_col = if active {
            lerp_rgb(Rgb(138, 138, 138), Rgb(255, 255, 255), p)
        } else {
            Rgb(56, 56, 56)
        };
        let core_r = (if active { 2.4 + 0.7 * p } else { 2.2 }) * scale;
        self.draw_aa_circle(cx, cy, core_r, core_col, 1.0);
    }

    fn draw_precision_switch(&mut self, r: RectI, scale: f32, on_t: f32, hover_t: f32) {
        let off_track = lerp_rgb(SW_OFF_TRACK, Rgb(40, 40, 40), hover_t);
        let track = lerp_rgb(off_track, ACCENT_WHITE, on_t);
        let border = lerp_rgb(
            lerp_rgb(SW_OFF_BORDER, Rgb(76, 76, 76), hover_t),
            ACCENT_WHITE,
            on_t,
        );
        self.draw_rounded_box(r, 3.0 * scale, track, Some(border));

        let pad = (2.5 * scale).round() as i32;
        let thumb_w = (10.0 * scale).round() as i32;
        let thumb_h = (r.h - pad * 2).max(2);
        let x_off = r.x + pad;
        let x_on = r.right() - pad - thumb_w;
        let thumb_x = (x_off as f32 + (x_on - x_off) as f32 * on_t).round() as i32;
        let thumb_col = lerp_rgb(
            lerp_rgb(SW_OFF_THUMB, Rgb(164, 164, 164), hover_t),
            BG_CANVAS,
            on_t,
        );
        self.draw_rounded_box(
            RectI::new(thumb_x, r.y + pad, thumb_w, thumb_h),
            1.6 * scale,
            thumb_col,
            None,
        );
    }

    fn draw_text(&mut self, font: HFONT, r: RectI, text: &str, col: Rgb, align: u32) {
        if self.hdc.is_null() || text.is_empty() {
            return;
        }
        let wide: Vec<u16> = OsStr::new(text).encode_wide().collect();
        let mut wr = r.to_win_rect();
        unsafe {
            SelectObject(self.hdc, font as _);
            SetTextColor(self.hdc, col.to_colorref());
            DrawTextW(
                self.hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut wr,
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | align,
            );
        }
        self.gdi_dirty = true;
    }

    fn draw_icon(&mut self, hicon: HICON, x: i32, y: i32, size: i32) {
        if !self.hdc.is_null() && !hicon.is_null() {
            unsafe {
                DrawIconEx(
                    self.hdc,
                    x,
                    y,
                    hicon,
                    size,
                    size,
                    0,
                    std::ptr::null_mut(),
                    DI_NORMAL,
                );
            }
            self.gdi_dirty = true;
        }
    }
}

impl Drop for DibCanvas {
    fn drop(&mut self) {
        self.release();
    }
}

#[inline]
fn blend_bgra(dst: u32, src: Rgb, alpha: f32) -> u32 {
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    let dr = ((dst >> 16) & 0xFF) as f32;
    let dg = ((dst >> 8) & 0xFF) as f32;
    let db = (dst & 0xFF) as f32;
    let r = (dr * inv + src.0 as f32 * a).round() as u32;
    let g = (dg * inv + src.1 as f32 * a).round() as u32;
    let b = (db * inv + src.2 as f32 * a).round() as u32;
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

fn point_in_poly10(px: f32, py: f32, pts: &[(f32, f32); 10]) -> bool {
    let mut inside = false;
    let mut j = 9;
    for i in 0..10 {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        let intersect = ((yi > py) != (yj > py))
            && (px < (xj - xi) * (py - yi) / (yj - yi + 1e-6) + xi);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn dist_to_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let len_sq = (vx * vx + vy * vy).max(1e-6);
    let t = (((px - ax) * vx + (py - ay) * vy) / len_sq).clamp(0.0, 1.0);
    let dx = px - (ax + t * vx);
    let dy = py - (ay + t * vy);
    (dx * dx + dy * dy).sqrt()
}

struct FontSet {
    ui_main: HFONT,
    ui_med: HFONT,
    ui_sub: HFONT,
    mono_wordmark: HFONT,
    mono_big: HFONT,
    mono_sub: HFONT,
    mono_micro: HFONT,
}

impl FontSet {
    fn create(dpi: u32) -> Self {
        let s = dpi as f32 / 96.0;
        Self {
            ui_main: make_font("Segoe UI", (13.0 * s).round() as i32, FW_NORMAL as i32),
            ui_med: make_font("Segoe UI", (12.5 * s).round() as i32, FW_MEDIUM as i32),
            ui_sub: make_font("Segoe UI", (11.0 * s).round() as i32, FW_NORMAL as i32),
            mono_wordmark: make_font("Consolas", (12.5 * s).round() as i32, FW_SEMIBOLD as i32),
            mono_big: make_font("Consolas", (17.5 * s).round() as i32, FW_NORMAL as i32),
            mono_sub: make_font("Consolas", (11.0 * s).round() as i32, FW_NORMAL as i32),
            mono_micro: make_font("Consolas", (10.0 * s).round() as i32, FW_NORMAL as i32),
        }
    }

    fn destroy(&mut self) {
        for f in [
            &mut self.ui_main,
            &mut self.ui_med,
            &mut self.ui_sub,
            &mut self.mono_wordmark,
            &mut self.mono_big,
            &mut self.mono_sub,
            &mut self.mono_micro,
        ] {
            if !f.is_null() {
                unsafe {
                    DeleteObject(*f as _);
                }
                *f = std::ptr::null_mut();
            }
        }
    }
}

impl Drop for FontSet {
    fn drop(&mut self) {
        self.destroy();
    }
}

fn make_font(face: &str, px_height: i32, weight: i32) -> HFONT {
    let wide: Vec<u16> = OsStr::new(face)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        CreateFontW(
            -px_height.max(8),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            1, // DEFAULT_CHARSET
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide.as_ptr(),
        )
    }
}

fn wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn write_tip(buf: &mut [u16; 128], text: &str) {
    buf.fill(0);
    for (dst, src) in buf.iter_mut().take(127).zip(OsStr::new(text).encode_wide()) {
        *dst = src;
    }
}

struct NativeApp {
    hwnd: HWND,
    search_hwnd: HWND,
    edit_bg_brush: HBRUSH,
    dpi: u32,
    client_w: i32,
    client_h: i32,
    visible: bool,

    canvas: DibCanvas,
    fonts: FontSet,
    nid: NOTIFYICONDATAW,
    tray_added: bool,

    engine: Arc<DpiEngine>,
    config: AppConfig,
    logger: AppLogger,
    scanner: ProcessScanner,
    icons: IconCache,

    elevated: bool,
    autostart_enabled: bool,
    autostart_checked: bool,
    active_tab: ActiveTab,
    include_background: bool,
    search_query: String,
    active_keys: HashSet<String>,
    apps: Vec<AppEntry>,
    filtered_indices: Vec<usize>,
    last_error: Option<String>,

    test_running: bool,
    test_result: Arc<Mutex<Option<ReachabilityResult>>>,

    scroll_apps: i32,
    scroll_status: i32,
    max_scroll_apps: i32,
    max_scroll_status: i32,

    mouse_pos: Option<(i32, i32)>,
    tracking_mouse: bool,
    focused: bool,
    hit_zones: Vec<HitZone>,
    hover_anim: HashMap<HitId, f32>,
    toggle_anim: HashMap<HitId, f32>,
    last_anim_tick: Instant,
    anim_timer_on: bool,
    scan_timer_on: bool,
    idle_trim_timer_on: bool,
}

impl NativeApp {
    fn new(hwnd: HWND, start_silent: bool) -> Self {
        let dpi = unsafe {
            let d = GetDpiForWindow(hwnd);
            if d == 0 { 96 } else { d }
        };
        let fonts = FontSet::create(dpi);
        let edit_bg_brush = unsafe { CreateSolidBrush(BG_CANVAS.to_colorref()) };

        let config = AppConfig::load();
        let logger = AppLogger::new();
        let elevated = is_elevated();

        if start_silent {
            logger.info("Windows başlangıcı ile sistem tepsisinde sessiz başlatıldı.");
        }
        if !elevated {
            logger.warn(
                "Uygulama Yönetici yetkisi olmadan başlatıldı. WinDivert sürücüsü için Yönetici olarak çalıştırın.",
            );
        }

        let initial_opts = EngineOptions {
            profile: config.dpi_profile,
            dns_redir_enabled: config.dns_redir_enabled,
            block_quic_for_targets: config.block_quic_for_targets,
        };
        let engine = Arc::new(DpiEngine::new(logger.clone(), initial_opts));
        engine.set_ui_notify_target(hwnd, WM_ENGINE_PULSE);
        engine.set_ui_state(!start_silent, false);

        let active_keys: HashSet<String> = if !config.global_mode && config.auto_attach {
            config
                .last_active_keys
                .iter()
                .map(|k| normalize_path(k))
                .filter(|n| !n.is_empty())
                .collect()
        } else {
            HashSet::new()
        };

        let mut cr: RECT = unsafe { zeroed() };
        unsafe {
            GetClientRect(hwnd, &mut cr);
        }
        let client_w = (cr.right - cr.left).max(400);
        let client_h = (cr.bottom - cr.top).max(460);

        let mut app = Self {
            hwnd,
            search_hwnd: std::ptr::null_mut(),
            edit_bg_brush,
            dpi,
            client_w,
            client_h,
            visible: !start_silent,
            canvas: DibCanvas::empty(),
            fonts,
            nid: unsafe { zeroed() },
            tray_added: false,
            engine,
            config,
            logger,
            scanner: ProcessScanner::new(),
            icons: IconCache::new(),
            elevated,
            autostart_enabled: false,
            autostart_checked: false,
            active_tab: ActiveTab::Apps,
            include_background: false,
            search_query: String::new(),
            active_keys,
            apps: Vec::new(),
            filtered_indices: Vec::new(),
            last_error: None,
            test_running: false,
            test_result: Arc::new(Mutex::new(None)),
            scroll_apps: 0,
            scroll_status: 0,
            max_scroll_apps: 0,
            max_scroll_status: 0,
            mouse_pos: None,
            tracking_mouse: false,
            focused: !start_silent,
            hit_zones: Vec::new(),
            hover_anim: HashMap::new(),
            toggle_anim: HashMap::new(),
            last_anim_tick: Instant::now(),
            anim_timer_on: false,
            scan_timer_on: false,
            idle_trim_timer_on: false,
        };

        app.install_tray_icon();

        // Restore Global Mode or Auto-Attach targets immediately
        if app.config.global_mode || !app.active_keys.is_empty() {
            if !app.config.global_mode {
                app.logger
                    .info("Otomatik bağlanma aktif — önceki hedef uygulamalar DPI'ya bağlanıyor...");
            }
            app.apply_routing();
        }

        if app.visible {
            app.ensure_search_edit();
            app.layout_search_edit();
            app.refresh_apps();
            app.sync_background_timers();
            app.schedule_idle_trim(1200);
        } else {
            trim_working_set();
            app.schedule_idle_trim(650);
        }

        app
    }

    fn ensure_autostart_checked(&mut self) {
        if !self.autostart_checked {
            self.autostart_enabled = is_windows_autostart_enabled();
            self.autostart_checked = true;
        }
    }

    fn sync_engine_ui_state(&self) {
        self.engine
            .set_ui_state(self.visible, self.active_tab == ActiveTab::Status);
    }

    #[inline]
    fn s(&self, logical: i32) -> i32 {
        ((logical as f32) * (self.dpi as f32 / 96.0)).round() as i32
    }

    #[inline]
    fn sf(&self, logical: f32) -> f32 {
        logical * (self.dpi as f32 / 96.0)
    }

    fn ensure_search_edit(&mut self) {
        if !self.search_hwnd.is_null() {
            return;
        }
        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let edit = CreateWindowExW(
                0,
                wide_null("EDIT").as_ptr(),
                wide_null("").as_ptr(),
                WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
                0,
                0,
                100,
                22,
                self.hwnd,
                ID_SEARCH_EDIT as _,
                hinst,
                std::ptr::null(),
            );
            if !edit.is_null() {
                SendMessageW(edit, WM_SETFONT, self.fonts.ui_med as WPARAM, 1);
                let cue = wide_null("Uygulama ara...");
                SendMessageW(edit, EM_SETCUEBANNER, 1, cue.as_ptr() as LPARAM);
                self.search_hwnd = edit;
            }
        }
    }

    fn layout_search_edit(&self) {
        if self.search_hwnd.is_null() {
            return;
        }
        unsafe {
            if self.active_tab == ActiveTab::Apps && self.visible {
                let top = self.apps_search_y();
                let x = self.s(36);
                let w = (self.client_w - self.s(154)).max(self.s(80));
                let h = self.s(18);
                let y = top + (self.s(36) - h) / 2 + 1;
                MoveWindow(self.search_hwnd, x, y, w, h, 1);
                ShowWindow(self.search_hwnd, SW_SHOW);
            } else {
                ShowWindow(self.search_hwnd, SW_HIDE);
            }
        }
    }

    fn alert_banner_height(&self) -> i32 {
        if self.last_error.is_some() || self.engine.load_error().is_some() || !self.elevated {
            self.s(30)
        } else {
            0
        }
    }

    fn apps_search_y(&self) -> i32 {
        self.s(48) + self.alert_banner_height() + self.s(52)
    }

    fn install_tray_icon(&mut self) {
        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let mut hicon = LoadIconW(hinst, std::ptr::without_provenance::<u16>(1));
            if hicon.is_null() {
                hicon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
            }
            self.nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            self.nid.hWnd = self.hwnd;
            self.nid.uID = 1;
            self.nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            self.nid.uCallbackMessage = WM_TRAY_ICON;
            self.nid.hIcon = hicon;
            let tip = self.tooltip_text();
            write_tip(&mut self.nid.szTip, &tip);
            Shell_NotifyIconW(NIM_ADD, &self.nid);
            self.tray_added = true;
        }
    }

    fn update_tray_tooltip(&mut self) {
        if !self.tray_added {
            return;
        }
        let tip = self.tooltip_text();
        write_tip(&mut self.nid.szTip, &tip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &self.nid);
        }
    }

    fn remove_tray_icon(&mut self) {
        if self.tray_added {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &self.nid);
            }
            self.tray_added = false;
        }
    }

    fn summary_text(&self) -> String {
        let running = self.engine.is_running();
        if self.config.global_mode && running {
            return "Tüm Sistem (Komple Açık)".to_string();
        }
        if self.active_keys.is_empty() || !running {
            return "Pasif".to_string();
        }
        let mut names: Vec<String> = self
            .active_keys
            .iter()
            .map(|k| {
                k.rsplit('\\')
                    .next()
                    .map(|exe| friendly_name(exe, k))
                    .unwrap_or_else(|| k.clone())
            })
            .collect();
        names.sort_by_key(|a| a.to_lowercase());
        match names.len() {
            0 => "Pasif".to_string(),
            1 => format!("Sadece {}", names[0]),
            2 => format!("{}, {}", names[0], names[1]),
            n => format!("{}, {} +{}", names[0], names[1], n - 2),
        }
    }

    fn tooltip_text(&self) -> String {
        let s = self.summary_text();
        if s == "Pasif" {
            "SoloDPI — Pasif".to_string()
        } else {
            format!("SoloDPI — {s}")
        }
    }

    fn apply_routing(&mut self) {
        let global = self.config.global_mode;
        let targets: Vec<String> = self.active_keys.iter().cloned().collect();
        match self.engine.set_routing(global, targets) {
            Ok(()) => {
                self.last_error = None;
            }
            Err(err) => {
                self.config.global_mode = false;
                self.config.save();
                self.active_keys.clear();
                self.last_error = Some(err.clone());
                self.logger.error(err);
            }
        }
        self.update_tray_tooltip();
        self.sync_background_timers();
        self.layout_search_edit();
        self.request_redraw();
    }

    fn sync_engine_options(&mut self) {
        self.config.save();
        let opts = EngineOptions {
            profile: self.config.dpi_profile,
            dns_redir_enabled: self.config.dns_redir_enabled,
            block_quic_for_targets: self.config.block_quic_for_targets,
        };
        if let Err(err) = self.engine.update_options(opts) {
            self.last_error = Some(err.clone());
            self.logger.error(err);
            self.layout_search_edit();
        }
        self.request_redraw();
    }

    fn toggle_global(&mut self) {
        self.config.global_mode = !self.config.global_mode;
        if self.config.global_mode {
            self.active_keys.clear();
            self.logger
                .info("Tüm Sistem (Komple Açık) etkinleştiriliyor...");
        } else {
            self.logger
                .info("Tüm Sistem kapatıldı — istediğiniz uygulamaları seçebilirsiniz.");
        }
        self.config.save();
        self.apply_routing();
        self.ensure_anim_timer();
    }

    fn stop_all_dpi(&mut self) {
        if self.config.global_mode || !self.active_keys.is_empty() || self.engine.is_running() {
            self.config.global_mode = false;
            self.config.last_active_keys.clear();
            self.config.save();
            self.active_keys.clear();
            self.apply_routing();
            self.ensure_anim_timer();
        }
    }

    fn toggle_app_at(&mut self, app_idx: usize) {
        let Some(app) = self.apps.get(app_idx).cloned() else {
            return;
        };
        if self.config.global_mode {
            self.config.global_mode = false;
            self.active_keys.clear();
            self.active_keys.insert(app.key.clone());
            self.logger.info(format!(
                "Tüm Sistem kapatıldı — {} DPI'ya bağlanıyor...",
                app.display_name
            ));
        } else if self.active_keys.contains(&app.key) {
            self.active_keys.remove(&app.key);
            self.logger.info(format!(
                "{} DPI yönlendirmesinden çıkarıldı.",
                app.display_name
            ));
        } else {
            self.active_keys.insert(app.key.clone());
            self.logger
                .info(format!("{} DPI'ya bağlandı.", app.display_name));
        }
        self.config.last_active_keys = self.active_keys.iter().cloned().collect();
        self.config.save();
        self.apply_routing();
        self.refresh_apps();
        self.ensure_anim_timer();
    }

    fn toggle_favorite_at(&mut self, app_idx: usize) {
        let Some(app) = self.apps.get(app_idx).cloned() else {
            return;
        };
        let key = normalize_path(&app.exe_path);
        let before = self.config.favorites.len();
        self.config
            .favorites
            .retain(|f| normalize_path(&f.exe_path) != key);
        if self.config.favorites.len() == before {
            self.config.favorites.push(PinnedApp {
                exe_path: app.exe_path.clone(),
                display_name: app.display_name.clone(),
            });
            self.logger
                .info(format!("{} sık kullanılanlara eklendi.", app.display_name));
        } else {
            self.logger.info(format!(
                "{} sık kullanılanlardan çıkarıldı.",
                app.display_name
            ));
        }
        self.config.save();
        self.refresh_apps();
        self.request_redraw();
    }

    fn unpin_app_at(&mut self, app_idx: usize) {
        let Some(app) = self.apps.get(app_idx).cloned() else {
            return;
        };
        self.config
            .pinned_apps
            .retain(|p| normalize_path(&p.exe_path) != app.key);
        if self.active_keys.remove(&app.key) {
            self.config.last_active_keys = self.active_keys.iter().cloned().collect();
            self.apply_routing();
        }
        self.config.save();
        self.refresh_apps();
        self.request_redraw();
    }

    /// Refreshes the running-application list and returns `true` only when the visible list changed.
    fn refresh_apps(&mut self) -> bool {
        let mut scanned = self.scanner.scan(self.include_background);
        let mut seen: HashSet<String> = scanned.iter().map(|a| a.key.clone()).collect();

        for fav in &self.config.favorites {
            let key = normalize_path(&fav.exe_path);
            if let Some(existing) = scanned.iter_mut().find(|a| a.key == key) {
                existing.is_favorite = true;
            } else if !seen.contains(&key) {
                seen.insert(key.clone());
                let exe_name = Path::new(&fav.exe_path)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| fav.exe_path.clone());
                scanned.push(AppEntry {
                    key,
                    exe_path: fav.exe_path.clone(),
                    exe_name,
                    display_name: fav.display_name.clone(),
                    process_count: 0,
                    has_window: false,
                    is_pinned: false,
                    is_favorite: true,
                });
            }
        }

        for pinned in &self.config.pinned_apps {
            let key = normalize_path(&pinned.exe_path);
            if let Some(existing) = scanned.iter_mut().find(|a| a.key == key) {
                existing.is_pinned = true;
            } else if !seen.contains(&key) {
                seen.insert(key.clone());
                let exe_name = Path::new(&pinned.exe_path)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| pinned.exe_path.clone());
                scanned.push(AppEntry {
                    key,
                    exe_path: pinned.exe_path.clone(),
                    exe_name,
                    display_name: pinned.display_name.clone(),
                    process_count: 0,
                    has_window: false,
                    is_pinned: true,
                    is_favorite: false,
                });
            }
        }

        for ak in &self.active_keys {
            if !seen.contains(ak) {
                seen.insert(ak.clone());
                let exe_name = Path::new(ak)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| ak.clone());
                scanned.push(AppEntry {
                    key: ak.clone(),
                    exe_path: ak.clone(),
                    display_name: friendly_name(&exe_name, ak),
                    exe_name,
                    process_count: 0,
                    has_window: false,
                    is_pinned: false,
                    is_favorite: false,
                });
            }
        }

        let active_ref = &self.active_keys;
        scanned.sort_by(|a, b| {
            let a_on = active_ref.contains(&a.key);
            let b_on = active_ref.contains(&b.key);
            b_on.cmp(&a_on)
                .then_with(|| b.is_favorite.cmp(&a.is_favorite))
                .then_with(|| (b.process_count > 0).cmp(&(a.process_count > 0)))
                .then_with(|| b.has_window.cmp(&a.has_window))
                .then_with(|| {
                    a.display_name
                        .to_lowercase()
                        .cmp(&b.display_name.to_lowercase())
                })
        });

        let changed = self.apps.len() != scanned.len()
            || self.apps.iter().zip(scanned.iter()).any(|(a, b)| {
                a.key != b.key
                    || a.process_count != b.process_count
                    || a.has_window != b.has_window
                    || a.is_favorite != b.is_favorite
                    || a.is_pinned != b.is_pinned
            });
        if changed {
            self.apps = scanned;
            self.rebuild_filtered_list();
        }
        changed
    }

    fn rebuild_filtered_list(&mut self) {
        let q = self.search_query.trim().to_lowercase();
        self.filtered_indices.clear();
        for (i, a) in self.apps.iter().enumerate() {
            if q.is_empty()
                || a.display_name.to_lowercase().contains(&q)
                || a.exe_name.to_lowercase().contains(&q)
            {
                self.filtered_indices.push(i);
            }
        }
        self.scroll_apps = self.scroll_apps.clamp(0, self.max_scroll_apps.max(0));
    }

    fn trigger_reachability_test(&mut self) {
        if self.test_running {
            return;
        }
        self.test_running = true;
        *self.test_result.lock().unwrap() = None;
        self.request_redraw();

        let engine = Arc::clone(&self.engine);
        let logger = self.logger.clone();
        let slot = Arc::clone(&self.test_result);
        let hwnd_raw = self.hwnd as usize;

        let _ = std::thread::Builder::new()
            .name("solodpi-test".into())
            .spawn(move || {
                let res = engine.run_reachability_test();
                logger.info(format!("Erişim testi: {}", res.summary));
                if let Ok(mut g) = slot.lock() {
                    *g = Some(res);
                }
                unsafe {
                    PostMessageW(hwnd_raw as HWND, WM_TEST_DONE, 0, 0);
                }
            });
    }

    fn ensure_anim_timer(&mut self) {
        if !self.visible {
            return;
        }
        self.cancel_idle_trim();
        if !self.anim_timer_on {
            self.last_anim_tick = Instant::now();
            unsafe {
                SetTimer(self.hwnd, TIMER_ANIM, 16, None);
            }
            self.anim_timer_on = true;
        }
    }

    fn stop_anim_timer(&mut self) {
        if self.anim_timer_on {
            unsafe {
                KillTimer(self.hwnd, TIMER_ANIM);
            }
            self.anim_timer_on = false;
        }
    }

    fn schedule_idle_trim(&mut self, delay_ms: u32) {
        unsafe {
            SetTimer(self.hwnd, TIMER_IDLE_TRIM, delay_ms, None);
        }
        self.idle_trim_timer_on = true;
    }

    fn cancel_idle_trim(&mut self) {
        if self.idle_trim_timer_on {
            unsafe {
                KillTimer(self.hwnd, TIMER_IDLE_TRIM);
            }
            self.idle_trim_timer_on = false;
        }
    }

    fn on_idle_trim(&mut self) {
        self.cancel_idle_trim();
        if !self.anim_timer_on {
            // DWM retains the composited window surface, so releasing our private DIB
            // backbuffer while idle frees 1-2.5 MB with zero visual flicker.
            self.canvas.release();
            trim_working_set();
        }
    }

    fn sync_background_timers(&mut self) {
        let want_scan = self.visible && self.focused && self.active_tab == ActiveTab::Apps;
        if want_scan && !self.scan_timer_on {
            unsafe {
                SetTimer(self.hwnd, TIMER_SCAN, 6000, None);
            }
            self.scan_timer_on = true;
        } else if !want_scan && self.scan_timer_on {
            unsafe {
                KillTimer(self.hwnd, TIMER_SCAN);
            }
            self.scan_timer_on = false;
        }
    }

    fn stop_all_timers(&mut self) {
        self.stop_anim_timer();
        if self.scan_timer_on {
            unsafe {
                KillTimer(self.hwnd, TIMER_SCAN);
            }
            self.scan_timer_on = false;
        }
        self.cancel_idle_trim();
    }

    fn release_hidden_ui_memory(&mut self) {
        self.canvas.release();
        self.icons.clear();
        self.scanner.clear();
        self.apps.clear();
        self.apps.shrink_to_fit();
        self.filtered_indices.clear();
        self.filtered_indices.shrink_to_fit();
        self.hit_zones.clear();
        self.hit_zones.shrink_to_fit();
        self.hover_anim.clear();
        self.hover_anim.shrink_to_fit();
        self.toggle_anim.clear();
        self.toggle_anim.shrink_to_fit();
    }

    fn hide_to_tray(&mut self) {
        self.visible = false;
        self.focused = false;
        self.mouse_pos = None;
        self.tracking_mouse = false;
        self.sync_engine_ui_state();
        self.stop_all_timers();
        self.release_hidden_ui_memory();
        hide_window(self.hwnd);
        trim_working_set();
        // Final one-shot trim after Windows finishes delivering post-hide messages
        self.schedule_idle_trim(650);
    }

    fn show_from_tray(&mut self) {
        self.cancel_idle_trim();
        self.visible = true;
        self.focused = true;
        self.sync_engine_ui_state();
        self.ensure_search_edit();
        self.refresh_apps();
        restore_window(self.hwnd);
        apply_dark_titlebar(self.hwnd);
        self.layout_search_edit();
        self.sync_background_timers();
        self.request_redraw();
    }

    fn quit_app(&mut self) {
        self.stop_all_timers();
        self.engine.stop();
        self.remove_tray_icon();
        self.canvas.release();
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }

    fn request_redraw(&self) {
        if self.visible && !self.hwnd.is_null() {
            unsafe {
                InvalidateRect(self.hwnd, std::ptr::null(), 0);
            }
        }
    }

    fn tick_animations(&mut self) {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_anim_tick)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        self.last_anim_tick = now;

        let hovered_id = self.hovered_hit_id();
        let mut any_moving = false;

        // Collect all tracked hover keys + currently hovered id
        if let Some(hid) = hovered_id {
            self.hover_anim.entry(hid).or_insert(0.0);
        }

        for (&id, val) in self.hover_anim.iter_mut() {
            let is_hov = hovered_id == Some(id);
            let target = if is_hov { 1.0 } else { 0.0 };
            let diff = target - *val;
            if diff.abs() < 0.0025 {
                *val = target;
            } else {
                // Hover-in ~120ms, hover-out ~240ms
                let speed = if is_hov { 16.0 } else { 6.5 };
                *val += diff * (1.0 - (-speed * dt).exp());
                any_moving = true;
            }
        }
        self.hover_anim.retain(|&id, &mut v| v > 0.0 || hovered_id == Some(id));

        // Update switch/tab toggle interpolations
        let targets = self.desired_toggle_targets();
        for (id, on) in targets {
            let target = if on { 1.0 } else { 0.0 };
            let val = self.toggle_anim.entry(id).or_insert(target);
            let diff = target - *val;
            if diff.abs() < 0.0025 {
                *val = target;
            } else {
                *val += diff * (1.0 - (-17.0 * dt).exp());
                any_moving = true;
            }
        }

        // Keep 60fps alive while a real live traffic pulse is breathing out (~920ms)
        if self.engine.global_pulse() > 0.005 {
            any_moving = true;
        }

        self.request_redraw();

        if !any_moving {
            self.stop_anim_timer();
            self.schedule_idle_trim(1000);
        }
    }

    fn desired_toggle_targets(&self) -> Vec<(HitId, bool)> {
        let mut list = Vec::with_capacity(self.apps.len() + 10);
        list.push((HitId::NavApps, self.active_tab == ActiveTab::Apps));
        list.push((HitId::NavStatus, self.active_tab == ActiveTab::Status));
        list.push((HitId::GlobalStrip, self.config.global_mode));
        list.push((HitId::SetAutoAttach, self.config.auto_attach));
        list.push((HitId::SetAutostart, self.autostart_enabled));
        list.push((HitId::SetDns, self.config.dns_redir_enabled));
        list.push((HitId::SetQuic, self.config.block_quic_for_targets));
        list.push((HitId::SetTray, self.config.minimize_to_tray));
        for (i, p) in DpiProfile::ALL.iter().enumerate() {
            list.push((HitId::ProfileBtn(i), self.config.dpi_profile == *p));
        }
        for &idx in &self.filtered_indices {
            if let Some(app) = self.apps.get(idx) {
                let is_on = !self.config.global_mode && self.active_keys.contains(&app.key);
                list.push((HitId::AppRow(idx), is_on));
            }
        }
        list
    }

    fn hovered_hit_id(&self) -> Option<HitId> {
        let (mx, my) = self.mouse_pos?;
        // Reverse order so top-most child buttons (star, ×) win over parent row
        for z in self.hit_zones.iter().rev() {
            if z.rect.contains(mx, my) {
                return Some(z.id);
            }
        }
        None
    }

    fn hover_val(&self, id: HitId) -> f32 {
        self.hover_anim.get(&id).copied().unwrap_or(0.0)
    }

    fn toggle_val(&self, id: HitId, fallback_on: bool) -> f32 {
        self.toggle_anim
            .get(&id)
            .copied()
            .unwrap_or(if fallback_on { 1.0 } else { 0.0 })
    }

    fn is_row_or_child_hovered(&self, row_idx: usize) -> f32 {
        self.hover_val(HitId::AppRow(row_idx))
            .max(self.hover_val(HitId::AppFav(row_idx)))
            .max(self.hover_val(HitId::AppUnpin(row_idx)))
    }

    fn paint(&mut self) {
        unsafe {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            if hdc.is_null() {
                return;
            }

            let mut cr: RECT = zeroed();
            GetClientRect(self.hwnd, &mut cr);
            let w = cr.right - cr.left;
            let h = cr.bottom - cr.top;
            self.client_w = w;
            self.client_h = h;

            if self.canvas.ensure(hdc, w, h) {
                self.render_frame();
                BitBlt(hdc, 0, 0, w, h, self.canvas.hdc, 0, 0, SRCCOPY);
            }

            EndPaint(self.hwnd, &ps);
        }
        if !self.anim_timer_on && !self.idle_trim_timer_on {
            self.schedule_idle_trim(1000);
        }
    }

    fn render_frame(&mut self) {
        let w = self.client_w;
        let h = self.client_h;
        let sf = self.sf(1.0);

        self.hit_zones.clear();
        self.canvas.fill_rect(RectI::new(0, 0, w, h), BG_CANVAS);

        let header_h = self.s(48);
        let footer_h = self.s(28);
        let footer_y = (h - footer_h).max(header_h);

        // Body
        match self.active_tab {
            ActiveTab::Apps => self.render_apps_body(header_h, footer_y, w, sf),
            ActiveTab::Status => self.render_status_body(header_h, footer_y, w, sf),
        }

        // Header
        self.render_header(w, header_h, sf);

        // Footer
        self.render_footer(w, footer_y, footer_h, sf);
    }

    fn render_header(&mut self, w: i32, header_h: i32, sf: f32) {
        let summary = self.summary_text();
        let is_active = summary != "Pasif";
        let g_pulse = self.engine.global_pulse();

        self.canvas
            .fill_rect(RectI::new(0, 0, w, header_h), BG_CANVAS);

        let dot_x = self.sf(20.0);
        let dot_y = (header_h as f32) * 0.5 - self.sf(5.5);
        self.canvas.draw_pulse_dot(dot_x, dot_y, sf, is_active, g_pulse);

        self.canvas.draw_text(
            self.fonts.mono_wordmark,
            RectI::new(self.s(31), self.s(6), self.s(140), self.s(20)),
            "SOLODPI",
            TEXT_BRIGHT,
            DT_LEFT,
        );
        self.canvas.draw_text(
            self.fonts.ui_sub,
            RectI::new(self.s(20), self.s(25), (w - self.s(195)).max(80), self.s(18)),
            &summary,
            if is_active { TEXT_DIM } else { TEXT_FAINT },
            DT_LEFT,
        );

        let status_r = RectI::new(w - self.s(72), 0, self.s(64), header_h);
        let apps_r = RectI::new(status_r.x - self.s(92), 0, self.s(90), header_h);

        self.draw_nav_tab(apps_r, HitId::NavApps, "Uygulamalar", self.active_tab == ActiveTab::Apps);
        self.draw_nav_tab(status_r, HitId::NavStatus, "Durum", self.active_tab == ActiveTab::Status);

        self.canvas.hline(0, w, header_h - 1, HAIRLINE);
    }

    fn draw_nav_tab(&mut self, r: RectI, id: HitId, label: &str, selected: bool) {
        self.hit_zones.push(HitZone {
            id,
            rect: r,
            clickable: true,
        });
        let h = self.hover_val(id);
        let sel = self.toggle_val(id, selected);

        let bg = lerp_rgb(BG_CANVAS, Rgb(24, 24, 24), h);
        let text_col = lerp_rgb(lerp_rgb(TEXT_FAINT, TEXT_BRIGHT, sel), TEXT_BRIGHT, h * 0.75);

        self.canvas.fill_rect(r, bg);
        self.canvas
            .draw_text(self.fonts.ui_med, r, label, text_col, DT_CENTER);

        if sel > 0.02 {
            let half = ((r.w as f32) * 0.34 * sel).round() as i32;
            let cx = r.x + r.w / 2;
            let ul_h = self.s(2).max(1);
            self.canvas.fill_rect_alpha(
                RectI::new(cx - half, r.bottom() - ul_h, half * 2, ul_h),
                ACCENT_WHITE,
                sel,
            );
        }
    }

    fn render_apps_body(&mut self, top_y: i32, bottom_y: i32, w: i32, sf: f32) {
        let mut y = top_y;

        // Optional compact alert banner
        let alert = self
            .last_error
            .clone()
            .or_else(|| self.engine.load_error().map(|s| s.to_string()))
            .or_else(|| {
                if !self.elevated {
                    Some("WinDivert sürücüsü için Yönetici yetkisi gerekli.".to_string())
                } else {
                    None
                }
            });
        if let Some(msg) = alert {
            let bh = self.s(30);
            self.canvas
                .fill_rect(RectI::new(0, y, w, bh), Rgb(24, 17, 17));
            self.canvas.draw_text(
                self.fonts.ui_sub,
                RectI::new(self.s(18), y, w - self.s(36), bh),
                &msg,
                Rgb(218, 172, 172),
                DT_LEFT,
            );
            self.canvas.hline(0, w, y + bh - 1, HAIRLINE);
            y += bh;
        }

        // Global mode toggle strip
        let global_h = self.s(52);
        let global_r = RectI::new(0, y, w, global_h);
        self.hit_zones.push(HitZone {
            id: HitId::GlobalStrip,
            rect: global_r,
            clickable: true,
        });
        let g_hov = self.hover_val(HitId::GlobalStrip);
        let g_on = self.toggle_val(HitId::GlobalStrip, self.config.global_mode);
        let g_pulse = if self.config.global_mode {
            self.engine.global_pulse()
        } else {
            0.0
        };

        let g_bg = lerp_rgb(
            lerp_rgb(BG_BAND, BG_ROW_ACTIVE, g_on),
            lerp_rgb(BG_ROW_HOVER, BG_ROW_ACTIVE_HOVER, g_on),
            g_hov,
        );
        self.canvas.fill_rect(global_r, g_bg);
        if g_on > 0.01 {
            let alpha = (g_on * 0.68 + g_pulse * 0.32).min(1.0);
            self.canvas
                .fill_rect_alpha(RectI::new(0, y, self.s(2).max(2), global_h), ACCENT_WHITE, alpha);
        }

        let x = self.s(20);
        self.canvas.draw_text(
            self.fonts.ui_main,
            RectI::new(x, y + self.s(8), self.s(88), self.s(18)),
            "Tüm Sistem",
            lerp_rgb(TEXT_MAIN, TEXT_BRIGHT, (g_on + g_hov).min(1.0)),
            DT_LEFT,
        );
        self.canvas.draw_text(
            self.fonts.mono_micro,
            RectI::new(x + self.s(84), y + self.s(9), self.s(110), self.s(16)),
            if self.config.global_mode {
                "KOMPLE AÇIK"
            } else {
                "KAPALI"
            },
            lerp_rgb(TEXT_FAINT, ACCENT_WHITE, g_on),
            DT_LEFT,
        );
        let g_sub = if self.config.global_mode {
            "Bilgisayardaki tüm uygulamalar DPI'dan geçiyor"
        } else {
            "Kapalı · Aşağıdan seçtiğin uygulamalar DPI'ya bağlanır"
        };
        self.canvas.draw_text(
            self.fonts.ui_sub,
            RectI::new(x, y + self.s(27), w - self.s(96), self.s(16)),
            g_sub,
            lerp_rgb(TEXT_FAINT, TEXT_DIM, (g_on * 0.5 + g_hov * 0.5).min(1.0)),
            DT_LEFT,
        );

        let sw_w = self.s(28);
        let sw_h = self.s(14);
        let sw_x = w - self.s(20) - sw_w;
        let sw_y = y + (global_h - sw_h) / 2;
        if g_on > 0.05 {
            self.canvas.draw_pulse_dot(
                (sw_x - self.s(16)) as f32,
                (y + global_h / 2) as f32,
                sf,
                true,
                g_pulse,
            );
        }
        self.canvas
            .draw_precision_switch(RectI::new(sw_x, sw_y, sw_w, sw_h), sf, g_on, g_hov);
        self.canvas.hline(0, w, y + global_h - 1, HAIRLINE);
        y += global_h;

        // Search bar (native EDIT control handles text input)
        let search_h = self.s(36);
        self.canvas
            .fill_rect(RectI::new(0, y, w, search_h), BG_CANVAS);

        let scx = self.sf(22.0);
        let scy = (y + search_h / 2) as f32 - self.sf(1.0);
        self.canvas
            .draw_aa_ring(scx, scy, self.sf(4.0), self.sf(1.2), TEXT_FAINT, 1.0);
        self.canvas.draw_aa_segment(
            (scx + self.sf(2.9), scy + self.sf(2.9)),
            (scx + self.sf(6.0), scy + self.sf(6.0)),
            self.sf(0.65),
            TEXT_FAINT,
            1.0,
        );

        let ref_r = RectI::new(w - self.s(62), y + self.s(6), self.s(48), self.s(24));
        let add_r = RectI::new(ref_r.x - self.s(54), y + self.s(6), self.s(50), self.s(24));
        self.draw_flat_action(add_r, HitId::ActAdd, "+ Ekle", false);
        self.draw_flat_action(ref_r, HitId::ActRefresh, "Yenile", false);
        self.canvas.hline(0, w, y + search_h - 1, HAIRLINE);
        y += search_h;

        // Scrollable application list
        let list_top = y;
        let list_h = (bottom_y - list_top).max(0);
        let list_clip = RectI::new(0, list_top, w, list_h);
        let row_h = self.s(46);
        let total_content = (self.filtered_indices.len() as i32) * row_h;
        self.max_scroll_apps = (total_content - list_h).max(0);
        self.scroll_apps = self.scroll_apps.clamp(0, self.max_scroll_apps);

        self.canvas.push_clip(list_clip);

        if self.filtered_indices.is_empty() {
            self.canvas.draw_text(
                self.fonts.ui_med,
                RectI::new(0, list_top + self.s(48), w, self.s(22)),
                "Eşleşen uygulama yok",
                TEXT_FAINT,
                DT_CENTER,
            );
            self.canvas.draw_text(
                self.fonts.ui_sub,
                RectI::new(0, list_top + self.s(70), w, self.s(18)),
                "Üstteki '+ Ekle' ile kapalı bir .exe ekleyebilirsin.",
                Rgb(62, 62, 62),
                DT_CENTER,
            );
            self.canvas.pop_clip();
            return;
        }

        let indices = self.filtered_indices.clone();
        for (vis_i, app_idx) in indices.into_iter().enumerate() {
            let ry = list_top + (vis_i as i32) * row_h - self.scroll_apps;
            if ry + row_h <= list_top || ry >= bottom_y {
                continue;
            }
            let app = self.apps[app_idx].clone();
            let is_on = !self.config.global_mode && self.active_keys.contains(&app.key);
            let pulse = if is_on {
                self.engine.app_pulse(&app.key)
            } else {
                0.0
            };

            let row_rect = RectI::new(0, ry, w, row_h);
            if let Some(hr) = row_rect.intersect(list_clip) {
                self.hit_zones.push(HitZone {
                    id: HitId::AppRow(app_idx),
                    rect: hr,
                    clickable: true,
                });
            }

            let h_val = self.is_row_or_child_hovered(app_idx);
            let a_val = self.toggle_val(HitId::AppRow(app_idx), is_on);
            let bg = lerp_rgb(
                lerp_rgb(BG_CANVAS, BG_ROW_ACTIVE, a_val),
                lerp_rgb(BG_ROW_HOVER, BG_ROW_ACTIVE_HOVER, a_val),
                h_val,
            );
            self.canvas.fill_rect(row_rect, bg);

            if a_val > 0.01 {
                let bar_alpha = (a_val * 0.66 + pulse * 0.34).min(1.0);
                self.canvas.fill_rect_alpha(
                    RectI::new(0, ry, self.s(2).max(2), row_h),
                    ACCENT_WHITE,
                    bar_alpha,
                );
            }

            // Application icon
            let icon_sz = self.s(18);
            let icon_x = self.s(19);
            let icon_y = ry + (row_h - icon_sz) / 2;
            if let Some(hicon) = self.icons.get_or_load(&app.key, &app.exe_path, icon_sz) {
                self.canvas.draw_icon(hicon, icon_x, icon_y, icon_sz);
            } else {
                let init = app
                    .display_name
                    .chars()
                    .next()
                    .unwrap_or('A')
                    .to_uppercase()
                    .to_string();
                self.canvas.draw_text(
                    self.fonts.mono_sub,
                    RectI::new(icon_x, icon_y, icon_sz, icon_sz),
                    &init,
                    TEXT_DIM,
                    DT_CENTER,
                );
            }

            // Name (Segoe UI) + technical subtitle (Consolas)
            let tx = self.s(48);
            let text_w = (w - self.s(158)).max(80);
            let title_col = lerp_rgb(
                lerp_rgb(Rgb(198, 198, 198), TEXT_BRIGHT, a_val),
                TEXT_BRIGHT,
                h_val * 0.85,
            );
            self.canvas.draw_text(
                self.fonts.ui_main,
                RectI::new(tx, ry + self.s(7), text_w, self.s(17)),
                &app.display_name,
                title_col,
                DT_LEFT,
            );

            let sub = if self.config.global_mode {
                format!("{} · tüm sistem", app.exe_name)
            } else if app.process_count > 1 {
                format!("{} · {}", app.exe_name, app.process_count)
            } else if app.process_count == 1 {
                app.exe_name.clone()
            } else {
                format!("{} · kapalı", app.exe_name)
            };
            let sub_col = lerp_rgb(TEXT_FAINT, TEXT_DIM, (h_val * 0.65 + a_val * 0.35).min(1.0));
            self.canvas.draw_text(
                self.fonts.mono_sub,
                RectI::new(tx, ry + self.s(24), text_w, self.s(15)),
                &sub,
                sub_col,
                DT_LEFT,
            );

            // Right controls: [×] [★] [● pulse] [switch]
            let sw_x = w - self.s(20) - sw_w;
            let sw_y = ry + (row_h - sw_h) / 2;
            let cy = ry + row_h / 2;

            if a_val > 0.05 {
                self.canvas
                    .draw_pulse_dot((sw_x - self.s(16)) as f32, cy as f32, sf, true, pulse);
            }

            let star_cx = if a_val > 0.05 {
                sw_x - self.s(38)
            } else {
                sw_x - self.s(20)
            };
            if app.is_favorite || h_val > 0.10 {
                let sr = RectI::new(star_cx - self.s(10), cy - self.s(10), self.s(20), self.s(20));
                if let Some(hr) = sr.intersect(list_clip) {
                    self.hit_zones.push(HitZone {
                        id: HitId::AppFav(app_idx),
                        rect: hr,
                        clickable: true,
                    });
                }
                let star_hov = self.hover_val(HitId::AppFav(app_idx));
                let (scol, sop) = if app.is_favorite {
                    (lerp_rgb(Rgb(176, 176, 176), TEXT_BRIGHT, star_hov), 1.0)
                } else {
                    (lerp_rgb(Rgb(110, 110, 110), TEXT_MAIN, star_hov), h_val * 0.85)
                };
                self.canvas.draw_star(
                    star_cx as f32,
                    cy as f32,
                    self.sf(5.4),
                    app.is_favorite,
                    scol,
                    sop,
                );
            }

            if app.is_pinned && h_val > 0.15 {
                let rmx = star_cx - self.s(22);
                let rr = RectI::new(rmx - self.s(9), cy - self.s(9), self.s(18), self.s(18));
                if let Some(hr) = rr.intersect(list_clip) {
                    self.hit_zones.push(HitZone {
                        id: HitId::AppUnpin(app_idx),
                        rect: hr,
                        clickable: true,
                    });
                }
                let rm_hov = self.hover_val(HitId::AppUnpin(app_idx));
                self.canvas.draw_text(
                    self.fonts.ui_main,
                    rr,
                    "×",
                    lerp_rgb(TEXT_FAINT, TEXT_BRIGHT, rm_hov),
                    DT_CENTER,
                );
            }

            self.canvas
                .draw_precision_switch(RectI::new(sw_x, sw_y, sw_w, sw_h), sf, a_val, h_val);

            self.canvas
                .hline(self.s(18), w - self.s(18), ry + row_h - 1, HAIRLINE_SOFT);
        }

        // Thin minimal scrollbar thumb when content overflows
        if self.max_scroll_apps > 0 && list_h > 20 {
            let ratio = list_h as f32 / (total_content as f32);
            let thumb_h = ((list_h as f32 * ratio).round() as i32).max(self.s(24));
            let track_h = list_h - thumb_h;
            let thumb_y =
                list_top + ((self.scroll_apps as f32 / self.max_scroll_apps as f32) * track_h as f32).round() as i32;
            self.canvas.fill_rect(
                RectI::new(w - self.s(4), thumb_y, self.s(2).max(2), thumb_h),
                Rgb(52, 52, 52),
            );
        }

        self.canvas.pop_clip();
    }

    fn render_status_body(&mut self, top_y: i32, bottom_y: i32, w: i32, sf: f32) {
        let stats = self.engine.stats();
        let logs = self.logger.snapshot();
        let test_res = self.test_result.lock().ok().and_then(|g| g.clone());

        let tel_h = self.s(56);
        let sec_h = self.s(28);
        let prof_bar_h = self.s(34);
        let prof_desc_h = self.s(24);
        let set_h = self.s(46);
        let act_h = self.s(38);
        let test_h = if test_res.is_some() { self.s(30) } else { 0 };
        let log_row_h = self.s(20);
        let log_count = logs.len().clamp(1, 16) as i32;
        let total_content = tel_h
            + sec_h
            + prof_bar_h
            + prof_desc_h
            + sec_h
            + set_h * 5
            + act_h
            + test_h
            + sec_h
            + self.s(12)
            + log_count * log_row_h
            + self.s(16);

        let view_h = (bottom_y - top_y).max(0);
        let view_clip = RectI::new(0, top_y, w, view_h);
        self.max_scroll_status = (total_content - view_h).max(0);
        self.scroll_status = self.scroll_status.clamp(0, self.max_scroll_status);

        self.canvas.push_clip(view_clip);

        let mut y = top_y - self.scroll_status;

        // 1. Telemetry strip
        let col_w = w / 4;
        let cells = [
            ("DPI", stats.dpi_bypassed.to_string()),
            ("DNS", stats.dns_redirected.to_string()),
            ("NORMAL", stats.passthrough.to_string()),
            ("QUIC→TCP", stats.quic_dropped.to_string()),
        ];
        for (i, (lbl, val)) in cells.iter().enumerate() {
            let cx = (i as i32) * col_w;
            let cw = if i == 3 { w - cx } else { col_w };
            let cr = RectI::new(cx, y, cw, tel_h);
            if let Some(hr) = cr.intersect(view_clip) {
                self.hit_zones.push(HitZone {
                    id: HitId::TelCell(i),
                    rect: hr,
                    clickable: false,
                });
                let h = self.hover_val(HitId::TelCell(i));
                self.canvas
                    .fill_rect(cr, lerp_rgb(BG_BAND, BG_ROW_HOVER, h));
                self.canvas.draw_text(
                    self.fonts.mono_micro,
                    RectI::new(cx + self.s(14), y + self.s(10), cw - self.s(18), self.s(14)),
                    lbl,
                    lerp_rgb(TEXT_FAINT, TEXT_DIM, h),
                    DT_LEFT,
                );
                self.canvas.draw_text(
                    self.fonts.mono_big,
                    RectI::new(cx + self.s(14), y + self.s(26), cw - self.s(18), self.s(22)),
                    val,
                    lerp_rgb(TEXT_MAIN, TEXT_BRIGHT, h),
                    DT_LEFT,
                );
                if i > 0 {
                    self.canvas
                        .vline(cx, y + self.s(10), y + tel_h - self.s(10), HAIRLINE);
                }
            }
        }
        self.canvas.hline(0, w, y + tel_h - 1, HAIRLINE);
        y += tel_h;

        // 2. DPI bypass method selector (all Turkey ISP presets)
        self.draw_section_header(y, w, sec_h, "DPI YÖNTEMİ (ISS PROFİLİ)");
        y += sec_h;

        let p_col_w = w / 4;
        for (i, prof) in DpiProfile::ALL.iter().enumerate() {
            let cx = (i as i32) * p_col_w;
            let cw = if i == 3 { w - cx } else { p_col_w };
            let pr = RectI::new(cx, y, cw, prof_bar_h);
            let id = HitId::ProfileBtn(i);
            let selected = self.config.dpi_profile == *prof;
            if let Some(hr) = pr.intersect(view_clip) {
                self.hit_zones.push(HitZone {
                    id,
                    rect: hr,
                    clickable: true,
                });
                let h = self.hover_val(id);
                let sel = self.toggle_val(id, selected);
                let bg = lerp_rgb(
                    lerp_rgb(BG_CANVAS, BG_ROW_ACTIVE, sel),
                    lerp_rgb(BG_ROW_HOVER, BG_ROW_ACTIVE_HOVER, sel),
                    h,
                );
                self.canvas.fill_rect(pr, bg);
                let tc = lerp_rgb(lerp_rgb(TEXT_DIM, TEXT_BRIGHT, sel), TEXT_BRIGHT, h * 0.7);
                self.canvas
                    .draw_text(self.fonts.mono_micro, pr, prof.short_label(), tc, DT_CENTER);
                if sel > 0.02 {
                    let bar_h = self.s(2).max(2);
                    self.canvas.fill_rect_alpha(
                        RectI::new(cx, y + prof_bar_h - bar_h, cw, bar_h),
                        ACCENT_WHITE,
                        sel,
                    );
                }
                if i > 0 {
                    self.canvas
                        .vline(cx, y + self.s(6), y + prof_bar_h - self.s(6), HAIRLINE_SOFT);
                }
            }
        }
        self.canvas.hline(0, w, y + prof_bar_h - 1, HAIRLINE_SOFT);
        y += prof_bar_h;

        self.canvas
            .fill_rect(RectI::new(0, y, w, prof_desc_h), BG_BAND);
        self.canvas.draw_text(
            self.fonts.ui_sub,
            RectI::new(self.s(20), y, w - self.s(36), prof_desc_h),
            self.config.dpi_profile.description(),
            TEXT_DIM,
            DT_LEFT,
        );
        self.canvas.hline(0, w, y + prof_desc_h - 1, HAIRLINE);
        y += prof_desc_h;

        // 3. Settings header
        self.draw_section_header(y, w, sec_h, "YÖNETİM VE AYARLAR");
        y += sec_h;

        // 4. Setting rows
        let settings = [
            (
                HitId::SetAutoAttach,
                "Otomatik Bağlanma",
                "Seçtiğin uygulamaları hatırlar; uygulama veya PC açılınca bağlar.",
                self.config.auto_attach,
            ),
            (
                HitId::SetAutostart,
                "Windows ile Tepside Sessiz Başlat",
                "PC açılınca pencere göstermeden sağ altta hazır bekler.",
                self.autostart_enabled,
            ),
            (
                HitId::SetDns,
                "DNS Yönlendirme",
                "Yandex DNS · 77.88.8.8:1253 / IPv6 2a02:6b8::feed:0ff:1253",
                self.config.dns_redir_enabled,
            ),
            (
                HitId::SetQuic,
                "QUIC → TCP Hızlı Geçiş",
                "Tarayıcıların beklemeden anında TCP/DPI kullanmasını sağlar.",
                self.config.block_quic_for_targets,
            ),
            (
                HitId::SetTray,
                "Kapatınca Sistem Tepsisine Küçült",
                "Pencere kapandığında DPI arka planda çalışmaya devam eder.",
                self.config.minimize_to_tray,
            ),
        ];

        let sw_w = self.s(28);
        let sw_h = self.s(14);
        for (id, title, desc, enabled) in settings {
            let rr = RectI::new(0, y, w, set_h);
            if let Some(hr) = rr.intersect(view_clip) {
                self.hit_zones.push(HitZone {
                    id,
                    rect: hr,
                    clickable: true,
                });
                let hv = self.hover_val(id);
                let ov = self.toggle_val(id, enabled);
                self.canvas
                    .fill_rect(rr, lerp_rgb(BG_CANVAS, BG_ROW_HOVER, hv));
                self.canvas.draw_text(
                    self.fonts.ui_med,
                    RectI::new(self.s(20), y + self.s(7), w - self.s(76), self.s(16)),
                    title,
                    lerp_rgb(TEXT_MAIN, TEXT_BRIGHT, hv),
                    DT_LEFT,
                );
                self.canvas.draw_text(
                    self.fonts.ui_sub,
                    RectI::new(self.s(20), y + self.s(24), w - self.s(76), self.s(15)),
                    desc,
                    lerp_rgb(TEXT_FAINT, TEXT_DIM, hv * 0.7),
                    DT_LEFT,
                );
                self.canvas.draw_precision_switch(
                    RectI::new(w - self.s(20) - sw_w, y + (set_h - sw_h) / 2, sw_w, sw_h),
                    sf,
                    ov,
                    hv,
                );
                self.canvas
                    .hline(self.s(18), w - self.s(18), y + set_h - 1, HAIRLINE_SOFT);
            }
            y += set_h;
        }

        // 4. Flat Command Action Strip
        self.canvas.fill_rect(RectI::new(0, y, w, act_h), BG_BAND);
        let btn_y = y + self.s(7);
        let btn_h = self.s(24);
        let mut bx = self.s(16);

        let test_lbl = if self.test_running { "Test..." } else { "Test Et" };
        self.draw_flat_action_clipped(
            RectI::new(bx, btn_y, self.s(58), btn_h),
            view_clip,
            HitId::ActTest,
            test_lbl,
            true,
        );
        bx += self.s(64);
        self.draw_flat_action_clipped(
            RectI::new(bx, btn_y, self.s(54), btn_h),
            view_clip,
            HitId::ActLogs,
            "Günlük",
            false,
        );
        bx += self.s(60);
        if self.engine.is_running() {
            self.draw_flat_action_clipped(
                RectI::new(bx, btn_y, self.s(74), btn_h),
                view_clip,
                HitId::ActStop,
                "DPI Durdur",
                true,
            );
        }
        self.draw_flat_action_clipped(
            RectI::new(w - self.s(62), btn_y, self.s(46), btn_h),
            view_clip,
            HitId::ActQuit,
            "Çıkış",
            false,
        );
        self.canvas.hline(0, w, y + act_h - 1, HAIRLINE);
        y += act_h;

        // 5. Inline Test Result Line
        if let Some(res) = test_res {
            self.canvas
                .fill_rect(RectI::new(0, y, w, test_h), Rgb(13, 13, 13));
            self.canvas.draw_aa_circle(
                self.sf(23.0),
                (y + test_h / 2) as f32,
                self.sf(2.7),
                if res.ok { ACCENT_WHITE } else { Rgb(196, 122, 122) },
                1.0,
            );
            self.canvas.draw_text(
                self.fonts.mono_sub,
                RectI::new(self.s(34), y, w - self.s(48), test_h),
                &res.summary,
                if res.ok { TEXT_MAIN } else { Rgb(218, 170, 170) },
                DT_LEFT,
            );
            self.canvas.hline(0, w, y + test_h - 1, HAIRLINE);
            y += test_h;
        }

        // 6. Terminal Log Header + Entries
        let drv_hdr = match self.engine.driver_path() {
            Some(p) => {
                let name = Path::new(&p)
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or(p);
                format!("GÜNLÜK · {name} 2.2")
            }
            None => "GÜNLÜK · WINDIVERT YOK".to_string(),
        };
        self.draw_section_header(y, w, sec_h, &drv_hdr);
        y += sec_h + self.s(6);

        if logs.is_empty() {
            self.canvas.draw_text(
                self.fonts.mono_sub,
                RectI::new(self.s(20), y, w - self.s(40), log_row_h),
                "Henüz kayıt yok.",
                TEXT_FAINT,
                DT_LEFT,
            );
        } else {
            for entry in logs.iter().rev().take(16) {
                if y + log_row_h > top_y && y < bottom_y {
                    let col = match entry.level {
                        LogLevel::Info => TEXT_DIM,
                        LogLevel::Warn => Rgb(196, 186, 152),
                        LogLevel::Error => Rgb(210, 152, 152),
                    };
                    self.canvas.draw_text(
                        self.fonts.mono_micro,
                        RectI::new(self.s(20), y, self.s(54), log_row_h),
                        &entry.time,
                        TEXT_FAINT,
                        DT_LEFT,
                    );
                    self.canvas.draw_text(
                        self.fonts.ui_sub,
                        RectI::new(self.s(76), y, w - self.s(92), log_row_h),
                        &entry.message,
                        col,
                        DT_LEFT,
                    );
                }
                y += log_row_h;
            }
        }

        // Thin minimal scrollbar thumb when Status view overflows
        if self.max_scroll_status > 0 && view_h > 20 {
            let ratio = view_h as f32 / (total_content as f32);
            let thumb_h = ((view_h as f32 * ratio).round() as i32).max(self.s(24));
            let track_h = view_h - thumb_h;
            let thumb_y = top_y
                + ((self.scroll_status as f32 / self.max_scroll_status as f32) * track_h as f32)
                    .round() as i32;
            self.canvas.fill_rect(
                RectI::new(w - self.s(4), thumb_y, self.s(2).max(2), thumb_h),
                Rgb(52, 52, 52),
            );
        }

        self.canvas.pop_clip();
    }

    fn draw_section_header(&mut self, y: i32, w: i32, h: i32, label: &str) {
        self.canvas.fill_rect(RectI::new(0, y, w, h), BG_CANVAS);
        self.canvas.draw_text(
            self.fonts.mono_micro,
            RectI::new(self.s(20), y + self.s(2), w - self.s(40), h - self.s(2)),
            label,
            TEXT_FAINT,
            DT_LEFT,
        );
        self.canvas.hline(0, w, y + h - 1, HAIRLINE_SOFT);
    }

    fn draw_flat_action(&mut self, r: RectI, id: HitId, label: &str, emphasize: bool) {
        self.hit_zones.push(HitZone {
            id,
            rect: r,
            clickable: true,
        });
        let h = self.hover_val(id);
        if h > 0.01 {
            self.canvas.fill_rect_alpha(r, BG_ROW_HOVER, h);
        }
        let col = lerp_rgb(if emphasize { TEXT_MAIN } else { TEXT_DIM }, TEXT_BRIGHT, h);
        self.canvas
            .draw_text(self.fonts.ui_sub, r, label, col, DT_CENTER);
    }

    fn draw_flat_action_clipped(
        &mut self,
        r: RectI,
        clip: RectI,
        id: HitId,
        label: &str,
        emphasize: bool,
    ) {
        if let Some(hr) = r.intersect(clip) {
            self.hit_zones.push(HitZone {
                id,
                rect: hr,
                clickable: true,
            });
            let h = self.hover_val(id);
            if h > 0.01 {
                self.canvas.fill_rect_alpha(r, BG_ROW_HOVER, h);
            }
            let col = lerp_rgb(if emphasize { TEXT_MAIN } else { TEXT_DIM }, TEXT_BRIGHT, h);
            self.canvas
                .draw_text(self.fonts.ui_sub, r, label, col, DT_CENTER);
        }
    }

    fn render_footer(&mut self, w: i32, y: i32, h: i32, sf: f32) {
        let running = self.engine.is_running();
        let stats = self.engine.stats();
        let pulse = self.engine.global_pulse();

        self.canvas.fill_rect(RectI::new(0, y, w, h), BG_BAND);
        self.canvas.hline(0, w, y, HAIRLINE);

        self.canvas
            .draw_pulse_dot(self.sf(18.0), (y + h / 2) as f32, sf, running, pulse);

        let ptag = self.config.dpi_profile.status_tag();
        let info = if running {
            format!(
                "{ptag} · dpi {} · dns {}",
                stats.dpi_bypassed, stats.dns_redirected
            )
        } else if !self.engine.driver_ready() {
            "windivert.dll bulunamadı".to_string()
        } else if self.config.dns_redir_enabled {
            format!("{ptag} · 77.88.8.8:1253")
        } else {
            format!("{ptag} · sistem dns")
        };
        self.canvas.draw_text(
            self.fonts.mono_micro,
            RectI::new(self.s(29), y, w - self.s(145), h),
            &info,
            TEXT_FAINT,
            DT_LEFT,
        );

        let bg_r = RectI::new(w - self.s(110), y + 2, self.s(96), h - 4);
        self.hit_zones.push(HitZone {
            id: HitId::FooterBg,
            rect: bg_r,
            clickable: true,
        });
        let bh = self.hover_val(HitId::FooterBg);
        self.canvas.draw_text(
            self.fonts.mono_micro,
            bg_r,
            if self.include_background {
                "tüm işlemler"
            } else {
                "pencereler"
            },
            lerp_rgb(TEXT_FAINT, TEXT_MAIN, bh),
            DT_RIGHT,
        );
    }

    fn handle_click(&mut self) {
        let Some(id) = self.hovered_hit_id() else {
            return;
        };
        match id {
            HitId::NavApps => {
                if self.active_tab != ActiveTab::Apps {
                    self.active_tab = ActiveTab::Apps;
                    self.sync_engine_ui_state();
                    self.ensure_search_edit();
                    self.layout_search_edit();
                    self.refresh_apps();
                    self.sync_background_timers();
                    self.ensure_anim_timer();
                }
            }
            HitId::NavStatus => {
                if self.active_tab != ActiveTab::Status {
                    self.active_tab = ActiveTab::Status;
                    self.sync_engine_ui_state();
                    self.ensure_autostart_checked();
                    self.layout_search_edit();
                    self.sync_background_timers();
                    self.ensure_anim_timer();
                }
            }
            HitId::GlobalStrip => self.toggle_global(),
            HitId::ActAdd => {
                if let Some(picked) = pick_exe_dialog(self.hwnd) {
                    let norm = normalize_path(&picked);
                    let exists = self
                        .config
                        .pinned_apps
                        .iter()
                        .any(|p| normalize_path(&p.exe_path) == norm);
                    if !exists {
                        let exe_name = Path::new(&picked)
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_else(|| picked.clone());
                        let name = friendly_name(&exe_name, &picked);
                        self.config.pinned_apps.push(PinnedApp {
                            exe_path: picked,
                            display_name: name,
                        });
                        self.config.save();
                    }
                    self.refresh_apps();
                    self.request_redraw();
                }
            }
            HitId::ActRefresh => {
                self.refresh_apps();
                self.request_redraw();
            }
            HitId::AppRow(idx) => self.toggle_app_at(idx),
            HitId::AppFav(idx) => self.toggle_favorite_at(idx),
            HitId::AppUnpin(idx) => self.unpin_app_at(idx),
            HitId::TelCell(_) => {}
            HitId::ProfileBtn(idx) => {
                if let Some(&prof) = DpiProfile::ALL.get(idx)
                    && self.config.dpi_profile != prof
                {
                    self.config.dpi_profile = prof;
                    self.logger
                        .info(format!("DPI yöntemi değiştirildi: {}", prof.short_label()));
                    self.sync_engine_options();
                    self.ensure_anim_timer();
                }
            }
            HitId::SetAutoAttach => {
                self.config.auto_attach = !self.config.auto_attach;
                if self.config.auto_attach {
                    self.config.last_active_keys = self.active_keys.iter().cloned().collect();
                }
                self.config.save();
                self.ensure_anim_timer();
            }
            HitId::SetAutostart => {
                let target = !self.autostart_enabled;
                match set_windows_autostart(target) {
                    Ok(()) => {
                        self.autostart_enabled = target;
                        self.logger.info(if target {
                            "Windows başlangıcında sessiz başlatma açıldı."
                        } else {
                            "Windows başlangıcında sessiz başlatma kapatıldı."
                        });
                    }
                    Err(e) => {
                        self.last_error = Some(e.clone());
                        self.logger.error(e);
                        self.layout_search_edit();
                    }
                }
                self.ensure_anim_timer();
            }
            HitId::SetDns => {
                self.config.dns_redir_enabled = !self.config.dns_redir_enabled;
                self.sync_engine_options();
                self.ensure_anim_timer();
            }
            HitId::SetQuic => {
                self.config.block_quic_for_targets = !self.config.block_quic_for_targets;
                self.sync_engine_options();
                self.ensure_anim_timer();
            }
            HitId::SetTray => {
                self.config.minimize_to_tray = !self.config.minimize_to_tray;
                self.config.save();
                self.ensure_anim_timer();
            }
            HitId::ActTest => self.trigger_reachability_test(),
            HitId::ActLogs => open_folder_in_explorer(self.logger.log_dir()),
            HitId::ActStop => self.stop_all_dpi(),
            HitId::ActQuit => self.quit_app(),
            HitId::FooterBg => {
                self.include_background = !self.include_background;
                self.refresh_apps();
                self.request_redraw();
            }
        }
    }

    fn show_tray_menu(&mut self) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let summary = self.summary_text();
            let s_status = wide_null(&format!("Durum: {summary}"));
            let s_open = wide_null("SoloDPI'ı Aç");
            let s_global = wide_null("Tüm Sistem (Komple Açık)");
            let s_stop = wide_null("DPI'ı Durdur");
            let s_quit = wide_null("Uygulamayı Kapat");

            AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, s_status.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, TRAY_CMD_OPEN, s_open.as_ptr());
            AppendMenuW(
                menu,
                MF_STRING | if self.config.global_mode { MF_CHECKED } else { 0 },
                TRAY_CMD_GLOBAL,
                s_global.as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING | if self.engine.is_running() { 0 } else { MF_GRAYED },
                TRAY_CMD_STOP,
                s_stop.as_ptr(),
            );
            AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(menu, MF_STRING, TRAY_CMD_QUIT, s_quit.as_ptr());

            let mut pt: POINT = zeroed();
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.hwnd);

            let selected = TrackPopupMenu(
                menu,
                TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                std::ptr::null(),
            ) as usize;
            PostMessageW(self.hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);

            match selected {
                TRAY_CMD_OPEN => self.show_from_tray(),
                TRAY_CMD_GLOBAL => {
                    self.toggle_global();
                    if !self.visible {
                        self.schedule_idle_trim(650);
                    }
                }
                TRAY_CMD_STOP => {
                    self.stop_all_dpi();
                    if !self.visible {
                        self.schedule_idle_trim(650);
                    }
                }
                TRAY_CMD_QUIT => self.quit_app(),
                _ => {
                    if !self.visible {
                        self.schedule_idle_trim(650);
                    }
                }
            }
        }
    }

    fn on_search_changed(&mut self) {
        if self.search_hwnd.is_null() {
            return;
        }
        unsafe {
            let len = GetWindowTextLengthW(self.search_hwnd);
            if len <= 0 {
                self.search_query.clear();
            } else {
                let mut buf = vec![0u16; (len as usize) + 1];
                let got = GetWindowTextW(self.search_hwnd, buf.as_mut_ptr(), buf.len() as i32);
                self.search_query = String::from_utf16_lossy(&buf[..got.max(0) as usize]);
            }
        }
        self.scroll_apps = 0;
        self.rebuild_filtered_list();
        self.request_redraw();
    }
}

impl Drop for NativeApp {
    fn drop(&mut self) {
        self.stop_all_timers();
        self.engine.stop();
        self.remove_tray_icon();
        if !self.edit_bg_brush.is_null() {
            unsafe {
                DeleteObject(self.edit_bg_brush as _);
            }
        }
    }
}

pub fn run(start_silent: bool) {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hinst = GetModuleHandleW(std::ptr::null());
        let cls_name = wide_null(MAIN_WINDOW_CLASS);
        let mut hicon = LoadIconW(hinst, std::ptr::without_provenance::<u16>(1));
        if hicon.is_null() {
            hicon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
        }

        let wc = WNDCLASSW {
            lpfnWndProc: Some(main_wnd_proc),
            hInstance: hinst,
            hIcon: hicon,
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            lpszClassName: cls_name.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);

        let style = WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN;
        let mut wr = RECT {
            left: 0,
            top: 0,
            right: 460,
            bottom: 600,
        };
        AdjustWindowRectEx(&mut wr, style, 0, 0);
        let win_w = wr.right - wr.left;
        let win_h = wr.bottom - wr.top;
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let win_x = ((screen_w - win_w) / 2).max(0);
        let win_y = ((screen_h - win_h) / 2).max(0);

        let hwnd = CreateWindowExW(
            0,
            cls_name.as_ptr(),
            wide_null(APP_TITLE).as_ptr(),
            style,
            if screen_w > 0 { win_x } else { CW_USEDEFAULT },
            if screen_h > 0 { win_y } else { CW_USEDEFAULT },
            win_w,
            win_h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return;
        }

        apply_dark_titlebar(hwnd);

        // Adjust initial size for actual monitor DPI BEFORE attaching NativeApp so
        // --silent startup never receives a premature visible WM_SIZE event.
        let dpi = GetDpiForWindow(hwnd);
        if dpi > 96 {
            let scale = dpi as f32 / 96.0;
            let mut dr = RECT {
                left: 0,
                top: 0,
                right: (460.0 * scale).round() as i32,
                bottom: (600.0 * scale).round() as i32,
            };
            AdjustWindowRectEx(&mut dr, style, 0, 0);
            let dw = dr.right - dr.left;
            let dh = dr.bottom - dr.top;
            let dx = ((screen_w - dw) / 2).max(0);
            let dy = ((screen_h - dh) / 2).max(0);
            MoveWindow(hwnd, dx, dy, dw, dh, 0);
        }

        let app = Box::new(NativeApp::new(hwnd, start_silent));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(app) as isize);

        if !start_silent {
            ShowWindow(hwnd, SW_SHOW);
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut NativeApp;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let app = &mut *ptr;

        match msg {
            WM_ERASEBKGND => 1, // Zero flicker: DIB backbuffer paints 100% of client area
            WM_PAINT => {
                app.paint();
                0
            }
            WM_ACTIVATE => {
                let active = (wparam & 0xFFFF) != 0;
                app.focused = active;
                app.sync_background_timers();
                if active {
                    if app.visible && app.active_tab == ActiveTab::Apps && app.refresh_apps() {
                        app.request_redraw();
                    }
                } else if app.visible && !app.anim_timer_on {
                    app.schedule_idle_trim(600);
                }
                0
            }
            WM_SIZE => {
                let state = wparam as u32;
                if state == SIZE_MINIMIZED {
                    app.visible = false;
                    app.focused = false;
                    app.sync_engine_ui_state();
                    app.stop_all_timers();
                    app.release_hidden_ui_memory();
                    trim_working_set();
                    app.schedule_idle_trim(650);
                } else {
                    app.client_w = (lparam & 0xFFFF) as i16 as i32;
                    app.client_h = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                    if IsWindowVisible(hwnd) != 0 {
                        let was_hidden = !app.visible;
                        app.visible = true;
                        app.focused = true;
                        app.sync_engine_ui_state();
                        app.ensure_search_edit();
                        app.layout_search_edit();
                        if was_hidden {
                            app.refresh_apps();
                            app.sync_background_timers();
                        }
                        app.request_redraw();
                    }
                }
                0
            }
            WM_GETMINMAXINFO => {
                let mmi = &mut *(lparam as *mut MINMAXINFO);
                mmi.ptMinTrackSize.x = app.s(400);
                mmi.ptMinTrackSize.y = app.s(460);
                0
            }
            WM_DPICHANGED => {
                let new_dpi = (wparam & 0xFFFF) as u32;
                if new_dpi > 0 && new_dpi != app.dpi {
                    app.dpi = new_dpi;
                    app.fonts = FontSet::create(new_dpi);
                    app.icons.clear();
                    if !app.search_hwnd.is_null() {
                        SendMessageW(app.search_hwnd, WM_SETFONT, app.fonts.ui_med as WPARAM, 1);
                    }
                    let suggested = &*(lparam as *const RECT);
                    MoveWindow(
                        hwnd,
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        1,
                    );
                    app.layout_search_edit();
                    app.request_redraw();
                }
                0
            }
            WM_MOUSEMOVE => {
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                let prev_hov = app.hovered_hit_id();
                app.mouse_pos = Some((x, y));
                if !app.tracking_mouse {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                    app.tracking_mouse = true;
                }
                if app.hovered_hit_id() != prev_hov {
                    app.ensure_anim_timer();
                }
                0
            }
            WM_MOUSELEAVE => {
                app.mouse_pos = None;
                app.tracking_mouse = false;
                app.ensure_anim_timer();
                0
            }
            WM_SETCURSOR => {
                let hit_test = (lparam & 0xFFFF) as u32;
                if hit_test == 1 {
                    let hand = app
                        .hovered_hit_id()
                        .and_then(|id| app.hit_zones.iter().find(|z| z.id == id))
                        .map(|z| z.clickable)
                        .unwrap_or(false);
                    let cur = LoadCursorW(
                        std::ptr::null_mut(),
                        if hand { IDC_HAND } else { IDC_ARROW },
                    );
                    SetCursor(cur);
                    return 1;
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_LBUTTONUP => {
                SetFocus(hwnd);
                let x = (lparam & 0xFFFF) as i16 as i32;
                let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                app.mouse_pos = Some((x, y));
                app.handle_click();
                0
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
                let step = -(delta * app.s(42)) / 120;
                match app.active_tab {
                    ActiveTab::Apps => {
                        let next = (app.scroll_apps + step).clamp(0, app.max_scroll_apps);
                        if next != app.scroll_apps {
                            app.scroll_apps = next;
                            app.request_redraw();
                            app.ensure_anim_timer();
                        }
                    }
                    ActiveTab::Status => {
                        let next = (app.scroll_status + step).clamp(0, app.max_scroll_status);
                        if next != app.scroll_status {
                            app.scroll_status = next;
                            app.request_redraw();
                            app.ensure_anim_timer();
                        }
                    }
                }
                0
            }
            WM_CTLCOLOREDIT => {
                let hdc = wparam as HDC;
                SetTextColor(hdc, TEXT_BRIGHT.to_colorref());
                SetBkColor(hdc, BG_CANVAS.to_colorref());
                app.edit_bg_brush as LRESULT
            }
            WM_COMMAND => {
                let id = wparam & 0xFFFF;
                let notify = ((wparam >> 16) & 0xFFFF) as u32;
                if id == ID_SEARCH_EDIT && notify == EN_CHANGE {
                    app.on_search_changed();
                }
                0
            }
            WM_TIMER => {
                match wparam {
                    TIMER_ANIM => app.tick_animations(),
                    TIMER_SCAN => {
                        if app.visible && app.focused && app.active_tab == ActiveTab::Apps {
                            if app.refresh_apps() {
                                app.request_redraw();
                            } else if !app.anim_timer_on {
                                trim_working_set();
                            }
                        }
                    }
                    TIMER_IDLE_TRIM => app.on_idle_trim(),
                    _ => {}
                }
                0
            }
            WM_ENGINE_PULSE => {
                if app.visible {
                    let is_pulse = wparam != 0;
                    if is_pulse {
                        app.ensure_anim_timer();
                    } else {
                        app.request_redraw();
                    }
                }
                0
            }
            WM_TEST_DONE => {
                app.test_running = false;
                app.request_redraw();
                0
            }
            WM_TRAY_SHOW_MAIN => {
                app.show_from_tray();
                0
            }
            WM_TRAY_ICON => {
                let mouse_msg = (lparam & 0xFFFF) as u32;
                if mouse_msg == WM_LBUTTONUP || mouse_msg == WM_LBUTTONDBLCLK {
                    app.show_from_tray();
                } else if mouse_msg == WM_RBUTTONUP {
                    app.show_tray_menu();
                }
                0
            }
            WM_CLOSE => {
                if app.config.minimize_to_tray {
                    app.hide_to_tray();
                } else {
                    app.quit_app();
                }
                0
            }
            WM_DESTROY => {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let _ = Box::from_raw(ptr);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
