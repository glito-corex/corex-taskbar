// corex-taskbar : barre des tâches + menu démarrer en Rust / Win32 pur.
// Zéro dépendance (FFI déclarée à la main), rendu logiciel (SDF) dans des fenêtres
// "layered" per-pixel alpha, 0% CPU au repos (aucun timer d'anim tant qu'on ne survole rien).
#![windows_subsystem = "windows"]
#![allow(non_snake_case, non_camel_case_types, static_mut_refs, clippy::too_many_arguments)]

use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};

// ============================== FFI ==============================
#[repr(C)] #[derive(Clone, Copy)] struct POINT { x: i32, y: i32 }
#[repr(C)] #[derive(Clone, Copy)] struct SIZE { cx: i32, cy: i32 }
#[repr(C)] #[derive(Clone, Copy)] struct RECT { left: i32, top: i32, right: i32, bottom: i32 }
#[repr(C)] struct MSG { hwnd: isize, message: u32, wparam: usize, lparam: isize, time: u32, pt: POINT }
#[repr(C)] struct WNDCLASSEXW {
    cb_size: u32, style: u32,
    lpfn_wnd_proc: Option<unsafe extern "system" fn(isize, u32, usize, isize) -> isize>,
    cb_cls_extra: i32, cb_wnd_extra: i32, h_instance: isize, h_icon: isize, h_cursor: isize,
    hbr_background: isize, lpsz_menu_name: *const u16, lpsz_class_name: *const u16, h_icon_sm: isize,
}
#[repr(C)] struct BLENDFUNCTION { op: u8, flags: u8, alpha: u8, fmt: u8 }
#[repr(C)] struct BITMAPINFOHEADER {
    size: u32, width: i32, height: i32, planes: u16, bit_count: u16, compression: u32,
    size_image: u32, xppm: i32, yppm: i32, clr_used: u32, clr_important: u32,
}
#[repr(C)] struct BITMAPINFO { h: BITMAPINFOHEADER, colors: [u32; 1] }
#[repr(C)] struct TRACKMOUSEEVENT { cb_size: u32, flags: u32, hwnd: isize, hover_time: u32 }
#[repr(C)] struct APPBARDATA { cb_size: u32, hwnd: isize, callback: u32, edge: u32, rc: RECT, lparam: isize }
#[repr(C)] #[derive(Clone, Copy)] struct FILETIME { lo: u32, hi: u32 }
#[repr(C)] struct WIN32_FIND_DATAW {
    attrs: u32, ct: FILETIME, at: FILETIME, wt: FILETIME, size_hi: u32, size_lo: u32,
    r0: u32, r1: u32, name: [u16; 260], alt: [u16; 14],
}

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn RegisterClassExW(c: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(ex: u32, cls: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
                       parent: isize, menu: isize, inst: isize, param: *const u8) -> isize;
    fn DefWindowProcW(h: isize, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut MSG, h: isize, a: u32, b: u32) -> i32;
    fn TranslateMessage(m: *const MSG) -> i32;
    fn DispatchMessageW(m: *const MSG) -> isize;
    fn PostQuitMessage(c: i32);
    fn ShowWindow(h: isize, c: i32) -> i32;
    fn UpdateLayeredWindow(h: isize, dst: isize, pdst: *const POINT, sz: *const SIZE, src: isize,
                           psrc: *const POINT, key: u32, bl: *const BLENDFUNCTION, flags: u32) -> i32;
    fn GetDC(h: isize) -> isize;
    fn ReleaseDC(h: isize, dc: isize) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn SetTimer(h: isize, id: usize, ms: u32, f: usize) -> usize;
    fn KillTimer(h: isize, id: usize) -> i32;
    fn TrackMouseEvent(t: *mut TRACKMOUSEEVENT) -> i32;
    fn LoadCursorW(i: isize, n: usize) -> isize;
    fn SetForegroundWindow(h: isize) -> i32;
    fn FindWindowW(c: *const u16, n: *const u16) -> isize;
    fn IsWindowVisible(h: isize) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn keybd_event(vk: u8, scan: u8, flags: u32, extra: usize);
    fn LockWorkStation() -> i32;
    fn DrawTextW(dc: isize, t: *const u16, n: i32, r: *mut RECT, f: u32) -> i32;
    fn RegisterWindowMessageW(s: *const u16) -> u32;
    fn DestroyWindow(h: isize) -> i32;
    fn PostMessageW(h: isize, m: u32, w: usize, l: isize) -> i32;
    fn RegisterHotKey(h: isize, id: i32, m: u32, vk: u32) -> i32;
    fn MessageBoxW(h: isize, t: *const u16, c: *const u16, f: u32) -> i32;
    fn ChangeWindowMessageFilterEx(h: isize, m: u32, a: u32, p: *mut u8) -> i32;
}
#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    fn CreateCompatibleDC(dc: isize) -> isize;
    fn CreateDIBSection(dc: isize, bmi: *const BITMAPINFO, usage: u32, bits: *mut *mut u32, sec: isize, off: u32) -> isize;
    fn SelectObject(dc: isize, o: isize) -> isize;
    fn CreateFontW(h: i32, w: i32, esc: i32, ori: i32, weight: i32, it: u32, ul: u32, so: u32, cs: u32,
                   op: u32, cp: u32, q: u32, pf: u32, face: *const u16) -> isize;
    fn SetBkMode(dc: isize, m: i32) -> i32;
    fn SetTextColor(dc: isize, c: u32) -> u32;
    fn GetDeviceCaps(dc: isize, i: i32) -> i32;
    fn GdiFlush() -> i32;
    fn DeleteDC(dc: isize) -> i32;
    fn DeleteObject(o: isize) -> i32;
    fn GetTextExtentPoint32W(dc: isize, s: *const u16, n: i32, sz: *mut SIZE) -> i32;
}
#[link(name = "shell32", kind = "raw-dylib")]
extern "system" {
    fn ShellExecuteW(h: isize, op: *const u16, file: *const u16, params: *const u16, dir: *const u16, show: i32) -> isize;
    fn SHAppBarMessage(msg: u32, d: *mut APPBARDATA) -> usize;
}
#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> isize;
    fn GetCurrentProcess() -> isize;
    fn SetProcessWorkingSetSize(h: isize, min: usize, max: usize) -> i32;
    fn ExpandEnvironmentStringsW(s: *const u16, d: *mut u16, n: u32) -> u32;
    fn FindFirstFileW(p: *const u16, d: *mut WIN32_FIND_DATAW) -> isize;
    fn FindNextFileW(h: isize, d: *mut WIN32_FIND_DATAW) -> i32;
    fn FindClose(h: isize) -> i32;
    fn CreateMutexW(a: *const u8, own: i32, name: *const u16) -> isize;
    fn GetLastError() -> u32;
    fn GetModuleFileNameW(h: isize, buf: *mut u16, n: u32) -> u32;
    fn CloseHandle(h: isize) -> i32;
    fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> isize;
}
#[link(name = "advapi32", kind = "raw-dylib")]
extern "system" {
    fn RegCreateKeyExW(h: isize, sub: *const u16, res: u32, class: *const u16, opts: u32, sam: u32,
                       sec: *const u8, out: *mut isize, disp: *mut u32) -> i32;
    fn RegSetValueExW(h: isize, name: *const u16, res: u32, ty: u32, data: *const u8, len: u32) -> i32;
    fn RegQueryValueExW(h: isize, name: *const u16, res: *mut u32, ty: *mut u32, data: *mut u8, len: *mut u32) -> i32;
    fn RegDeleteValueW(h: isize, name: *const u16) -> i32;
    fn RegCloseKey(h: isize) -> i32;
    fn OpenProcessToken(h: isize, access: u32, tok: *mut isize) -> i32;
    fn GetTokenInformation(tok: isize, class: u32, info: *mut u8, len: u32, ret: *mut u32) -> i32;
}

// ============================== Constantes ==============================
const NB: usize = 9; // 0 = démarrer, 1..7 = raccourcis, 8 = réglages
const ITEMS: [i8; 11] = [0, -1, 1, 2, 3, 4, 5, 6, 7, -1, 8]; // -1 = séparateur
const BTN: f32 = 44.0; const GAP: f32 = 8.0; const PAD: f32 = 8.0; const BARH: f32 = 60.0; const RAD: f32 = 20.0;
const MX: f32 = 14.0;   // marge latérale transparente (pour le grossissement)
const TOPR: f32 = 14.0; // marge haute transparente
const GAPB: f32 = 10.0; // espace entre la barre et le bas de l'écran
const MW: f32 = 440.0; const MH: f32 = 560.0; const ROWS: usize = 9; const ROWH: f32 = 44.0; const LY: f32 = 78.0;
const BG: u32 = 0xF21A1B1E; const BORDER: u32 = 0xFF2C2D32; const BTNC: u32 = 0xFF2B2C30; const BTNH: u32 = 0xFF3D3E45;
const SEPC: u32 = 0xFF3A3B40; const ICON: u32 = 0xFFE9E9EB; const DIM: u32 = 0xFF8C8D94;
const WM_APP: u32 = 0x8000;
const WM_FREE: u32 = 0x8001; // destruction différée du menu
const HKCU: isize = 0x8000_0001u32 as i32 as isize;
const HKLM: isize = 0x8000_0002u32 as i32 as isize;

// ============================== Canvas (rendu SDF, alpha prémultiplié) ==============================
struct Canvas { p: *mut u32, w: i32, h: i32 }
fn rr_d(px: f32, py: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = px.abs() - hx; let qy = py.abs() - hy;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}
impl Canvas {
    unsafe fn clear(&mut self) { std::ptr::write_bytes(self.p, 0, (self.w * self.h) as usize) }
    #[inline]
    unsafe fn put(&mut self, x: i32, y: i32, col: u32, cov: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return }
        let a = ((col >> 24) as f32 * cov) as u32;
        if a == 0 { return }
        let q = self.p.add((y * self.w + x) as usize);
        if a >= 255 { *q = col | 0xFF00_0000; return }
        let d = *q; let ia = 255 - a;
        let r = ((col >> 16) & 255) * a / 255 + ((d >> 16) & 255) * ia / 255;
        let g = ((col >> 8) & 255) * a / 255 + ((d >> 8) & 255) * ia / 255;
        let b = (col & 255) * a / 255 + (d & 255) * ia / 255;
        let al = a + ((d >> 24) & 255) * ia / 255;
        *q = al << 24 | r << 16 | g << 8 | b;
    }
    unsafe fn shape(&mut self, bx: (f32, f32, f32, f32), col: u32, f: impl Fn(f32, f32) -> f32) {
        let xa = ((bx.0.floor() as i32) - 1).max(0); let ya = ((bx.1.floor() as i32) - 1).max(0);
        let xb = ((bx.2.ceil() as i32) + 1).min(self.w); let yb = ((bx.3.ceil() as i32) + 1).min(self.h);
        for y in ya..yb {
            for x in xa..xb {
                let cv = 0.5 - f(x as f32 + 0.5, y as f32 + 0.5);
                if cv > 0.0 { self.put(x, y, col, cv.min(1.0)) }
            }
        }
    }
    unsafe fn fill_rr(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, col: u32) {
        let r = r.min(w.min(h) / 2.0);
        let (cx, cy, hx, hy) = (x + w / 2.0, y + h / 2.0, w / 2.0 - r, h / 2.0 - r);
        self.shape((x, y, x + w, y + h), col, move |px, py| rr_d(px - cx, py - cy, hx, hy, r));
    }
    unsafe fn stroke_rr(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, sw: f32, col: u32) {
        let r = r.min(w.min(h) / 2.0);
        let (cx, cy, hx, hy) = (x + w / 2.0, y + h / 2.0, w / 2.0 - r, h / 2.0 - r);
        self.shape((x - sw, y - sw, x + w + sw, y + h + sw), col,
                   move |px, py| rr_d(px - cx, py - cy, hx, hy, r).abs() - sw / 2.0);
    }
    unsafe fn line(&mut self, ax: f32, ay: f32, bx: f32, by: f32, sw: f32, col: u32) {
        let (dx, dy) = (bx - ax, by - ay); let l2 = (dx * dx + dy * dy).max(1e-6);
        self.shape((ax.min(bx) - sw, ay.min(by) - sw, ax.max(bx) + sw, ay.max(by) + sw), col, move |px, py| {
            let t = (((px - ax) * dx + (py - ay) * dy) / l2).clamp(0.0, 1.0);
            (px - ax - dx * t).hypot(py - ay - dy * t) - sw / 2.0
        });
    }
    unsafe fn ring(&mut self, cx: f32, cy: f32, r: f32, sw: f32, col: u32) {
        self.shape((cx - r - sw, cy - r - sw, cx + r + sw, cy + r + sw), col,
                   move |px, py| ((px - cx).hypot(py - cy) - r).abs() - sw / 2.0);
    }
}

// ============================== Texte (GDI -> masque de couverture) ==============================
static mut TDC: isize = 0;
static mut TBITS: *mut u32 = null_mut();
static mut TWV: i32 = 0;
static mut THV: i32 = 0;
static mut FONT: [isize; 2] = [0; 2];
static mut TBM: isize = 0;

// fl : 1 = centré horizontalement
unsafe fn text(c: &mut Canvas, s: &str, x: f32, y: f32, w: f32, h: f32, col: u32, font: usize, fl: u32) {
    let (x, y) = (x.round() as i32, y.round() as i32);
    let w = (w as i32).min(TWV); let h = (h as i32).min(THV);
    if w <= 0 || h <= 0 { return }
    for r in 0..h { std::ptr::write_bytes(TBITS.add((r * TWV) as usize), 0, w as usize) }
    SelectObject(TDC, FONT[font]);
    let u: Vec<u16> = s.encode_utf16().collect();
    let mut rc = RECT { left: 0, top: 0, right: w, bottom: h };
    DrawTextW(TDC, u.as_ptr(), u.len() as i32, &mut rc, 0x20 | 0x4 | 0x800 | 0x8000 | fl);
    GdiFlush();
    for r in 0..h {
        for q in 0..w {
            let v = *TBITS.add((r * TWV + q) as usize) & 0xFF;
            if v != 0 { c.put(x + q, y + r, col, v as f32 / 255.0) }
        }
    }
}

unsafe fn text_init(s: f32, wd: i32) {
    TWV = wd; THV = (46.0 * s).ceil() as i32;
    let (dc, bm, bits) = mk_dib(TWV, THV);
    TDC = dc; TBM = bm; TBITS = bits; SetBkMode(TDC, 1); SetTextColor(TDC, 0x00FF_FFFF);
    let face = w("Segoe UI");
    FONT[0] = CreateFontW(-((15.0 * s).round() as i32), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());
    FONT[1] = CreateFontW(-((13.0 * s).round() as i32), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());
}
unsafe fn text_free() {
    if TDC == 0 { return }
    DeleteObject(FONT[0]); DeleteObject(FONT[1]); DeleteDC(TDC); DeleteObject(TBM);
    TDC = 0; TBM = 0; TBITS = null_mut(); FONT = [0; 2];
}
unsafe fn text_w(s: &str, font: usize) -> i32 {
    SelectObject(TDC, FONT[font]);
    let u: Vec<u16> = s.encode_utf16().collect(); let mut sz = SIZE { cx: 0, cy: 0 };
    GetTextExtentPoint32W(TDC, u.as_ptr(), u.len() as i32, &mut sz); sz.cx
}

// ============================== Icônes (grille 24x24 façon Lucide) ==============================
struct Ico { ox: f32, oy: f32, k: f32, col: u32 }
impl Ico {
    unsafe fn lw(&self, c: &mut Canvas, a: (f32, f32), b: (f32, f32), w: f32) {
        c.line(self.ox + a.0 * self.k, self.oy + a.1 * self.k, self.ox + b.0 * self.k, self.oy + b.1 * self.k, w * self.k, self.col)
    }
    unsafe fn l(&self, c: &mut Canvas, a: (f32, f32), b: (f32, f32)) { self.lw(c, a, b, 2.0) }
    unsafe fn pl(&self, c: &mut Canvas, p: &[(f32, f32)]) { for q in p.windows(2) { self.l(c, q[0], q[1]) } }
    unsafe fn rr(&self, c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32) {
        c.stroke_rr(self.ox + x * self.k, self.oy + y * self.k, w * self.k, h * self.k, r * self.k, 2.0 * self.k, self.col)
    }
    unsafe fn fr(&self, c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32) {
        c.fill_rr(self.ox + x * self.k, self.oy + y * self.k, w * self.k, h * self.k, r * self.k, self.col)
    }
    unsafe fn ring(&self, c: &mut Canvas, x: f32, y: f32, r: f32) {
        c.ring(self.ox + x * self.k, self.oy + y * self.k, r * self.k, 2.0 * self.k, self.col)
    }
}
unsafe fn icon(c: &mut Canvas, id: usize, cx: f32, cy: f32, k: f32) {
    let i = Ico { ox: cx - 12.0 * k, oy: cy - 12.0 * k, k, col: ICON };
    match id {
        0 => { // logo Windows
            i.fr(c, 3.0, 3.0, 8.0, 8.0, 1.4); i.fr(c, 13.0, 3.0, 8.0, 8.0, 1.4);
            i.fr(c, 3.0, 13.0, 8.0, 8.0, 1.4); i.fr(c, 13.0, 13.0, 8.0, 8.0, 1.4);
        }
        1 | 2 => { // écran (2 = écran + flèche)
            i.rr(c, 2.0, 3.0, 20.0, 14.0, 2.0); i.l(c, (8.0, 21.0), (16.0, 21.0)); i.l(c, (12.0, 17.0), (12.0, 21.0));
            if id == 2 { i.l(c, (12.0, 8.5), (12.0, 13.5)); i.pl(c, &[(9.5, 11.0), (12.0, 8.5), (14.5, 11.0)]); }
        }
        3 => { // dossier + flèche
            i.rr(c, 2.0, 7.0, 20.0, 13.0, 2.5); i.pl(c, &[(2.0, 7.0), (2.0, 5.0), (3.0, 4.0), (8.5, 4.0), (10.5, 7.0)]);
            i.l(c, (12.0, 10.0), (12.0, 17.0)); i.pl(c, &[(9.0, 14.5), (12.0, 17.5), (15.0, 14.5)]);
        }
        4 => { // copier
            i.rr(c, 8.0, 8.0, 14.0, 14.0, 2.0);
            i.pl(c, &[(4.0, 16.0), (2.6, 15.4), (2.0, 14.0), (2.0, 4.0), (2.6, 2.6), (4.0, 2.0), (14.0, 2.0), (15.4, 2.6), (16.0, 4.0)]);
        }
        5 => { // image
            i.rr(c, 3.0, 3.0, 18.0, 18.0, 2.0); i.ring(c, 9.0, 9.0, 2.0);
            i.pl(c, &[(21.0, 15.0), (18.0, 12.0), (15.5, 12.0), (6.0, 21.0)]);
        }
        6 => { // corbeille
            i.l(c, (3.0, 6.0), (21.0, 6.0));
            i.pl(c, &[(19.0, 6.0), (19.0, 20.0), (18.0, 21.0), (6.0, 21.0), (5.0, 20.0), (5.0, 6.0)]);
            i.pl(c, &[(8.0, 6.0), (8.0, 4.0), (9.0, 3.0), (15.0, 3.0), (16.0, 4.0), (16.0, 6.0)]);
            i.l(c, (10.0, 11.0), (10.0, 17.0)); i.l(c, (14.0, 11.0), (14.0, 17.0));
        }
        7 => { i.pl(c, &[(4.0, 17.0), (10.0, 11.0), (4.0, 5.0)]); i.l(c, (12.0, 19.0), (20.0, 19.0)); }
        _ => { // engrenage
            i.ring(c, 12.0, 12.0, 3.0); i.ring(c, 12.0, 12.0, 7.0);
            for n in 0..8 {
                let (sn, cs) = (n as f32 * 0.785398).sin_cos();
                i.lw(c, (12.0 + cs * 7.6, 12.0 + sn * 7.6), (12.0 + cs * 10.2, 12.0 + sn * 10.2), 3.2);
            }
        }
    }
}

fn lerp(a: u32, b: u32, t: f32) -> u32 {
    let mut o = 0u32;
    for sh in [0u32, 8, 16, 24] {
        let x = ((a >> sh) & 255) as f32; let y = ((b >> sh) & 255) as f32;
        o |= ((x + (y - x) * t) as u32) << sh;
    }
    o
}

// ============================== État ==============================
struct Surf { hwnd: isize, dc: isize, bm: isize, bits: *mut u32, w: i32, h: i32 }
struct Entry { name: String, lname: String, path: Vec<u16> }
struct App {
    s: f32, bar: Surf, menu: Option<Surf>, mpw: i32, mph: i32, caret: bool, reserve: bool, bx: i32, by: i32, mx: i32, my: i32, barw: f32,
    slot: [f32; NB], sepx: [f32; 2], anim: [f32; NB], hover: isize, tracking: bool, timer: bool,
    menu_open: bool, mtrack: bool, entries: Vec<Entry>, loaded: bool, filter: String, shown: Vec<usize>,
    scroll: usize, mh: i32, confirm: i32, saved: bool, old_state: usize, tbmsg: u32, done: bool,
}
static mut APP: *mut App = null_mut();
fn app() -> &'static mut App { unsafe { &mut *APP } }
fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

unsafe fn push(sf: &Surf, x: i32, y: i32) {
    let pd = POINT { x, y }; let ps = POINT { x: 0, y: 0 }; let sz = SIZE { cx: sf.w, cy: sf.h };
    let bl = BLENDFUNCTION { op: 0, flags: 0, alpha: 255, fmt: 1 };
    UpdateLayeredWindow(sf.hwnd, 0, &pd, &sz, sf.dc, &ps, 0, &bl, 2);
}
unsafe fn mk_dib(w: i32, h: i32) -> (isize, isize, *mut u32) {
    let dc = CreateCompatibleDC(0);
    let mut bi: BITMAPINFO = zeroed();
    bi.h.size = 40; bi.h.width = w; bi.h.height = -h; bi.h.planes = 1; bi.h.bit_count = 32;
    let mut bits: *mut u32 = null_mut();
    let bm = CreateDIBSection(dc, &bi, 0, &mut bits, 0, 0);
    SelectObject(dc, bm);
    (dc, bm, bits)
}
unsafe fn mk_surf(hwnd: isize, w: i32, h: i32) -> Surf { let (dc, bm, bits) = mk_dib(w, h); Surf { hwnd, dc, bm, bits, w, h } }
unsafe fn trim() { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); }

unsafe fn place(a: &mut App) {
    let s = a.s; let sw = GetSystemMetrics(0); let sh = GetSystemMetrics(1);
    a.bx = (sw - a.bar.w) / 2; a.by = sh - a.bar.h - (GAPB * s) as i32;
    a.mx = (sw - a.mpw) / 2; a.my = a.by + (TOPR * s) as i32 - a.mph - (12.0 * s) as i32;
}

// ============================== Taskbar Windows : masquer / restaurer ==============================
unsafe fn hide_tb(a: &mut App) {
    let tb = FindWindowW(w("Shell_TrayWnd").as_ptr(), null());
    if tb == 0 { return }
    let mut d: APPBARDATA = zeroed(); d.cb_size = size_of::<APPBARDATA>() as u32; d.hwnd = tb;
    if !a.saved { a.old_state = SHAppBarMessage(4, &mut d); a.saved = true } // ABM_GETSTATE
    d.lparam = (a.old_state | 1) as isize; // ABS_AUTOHIDE : libère la zone de travail
    SHAppBarMessage(10, &mut d);            // ABM_SETSTATE
    ShowWindow(tb, 0);
}
unsafe fn appbar_setup(a: &mut App, new: bool) {
    let mut d: APPBARDATA = zeroed(); d.cb_size = size_of::<APPBARDATA>() as u32; d.hwnd = a.bar.hwnd;
    if new { d.callback = WM_APP; SHAppBarMessage(0, &mut d); } // ABM_NEW
    let sw = GetSystemMetrics(0); let sh = GetSystemMetrics(1);
    let reserve = ((BARH + 2.0 * GAPB) * a.s) as i32;
    d.edge = 3; d.rc = RECT { left: 0, top: sh - reserve, right: sw, bottom: sh };
    SHAppBarMessage(2, &mut d); // ABM_QUERYPOS
    d.rc.top = d.rc.bottom - reserve;
    SHAppBarMessage(3, &mut d); // ABM_SETPOS
}
unsafe fn cleanup() {
    if APP.is_null() { return }
    let a = app(); if a.done { return } a.done = true;
    let mut d: APPBARDATA = zeroed(); d.cb_size = size_of::<APPBARDATA>() as u32; d.hwnd = a.bar.hwnd;
    if a.reserve { SHAppBarMessage(1, &mut d); } // ABM_REMOVE
    let tb = FindWindowW(w("Shell_TrayWnd").as_ptr(), null());
    if tb != 0 {
        d.hwnd = tb; d.lparam = a.old_state as isize; SHAppBarMessage(10, &mut d);
        ShowWindow(tb, 5);
    }
}

// ============================== Actions ==============================
unsafe fn open(s: &str, params: Option<&str>, show: i32) -> isize {
    let p = params.map(w);
    ShellExecuteW(0, w("open").as_ptr(), w(s).as_ptr(), p.as_ref().map_or(null(), |v| v.as_ptr()), null(), show)
}
// L'app tourne en admin : pour que les programmes lancés NE soient PAS admin, on passe par explorer.exe
// (le shell déjà en cours, non élevé, ouvre la cible à notre place).
unsafe fn open_user(t: &str) {
    let arg = if t.starts_with("shell:") || t.starts_with("ms-settings:") { t.to_string() } else { format!("\"{}\"", t) };
    ShellExecuteW(0, w("open").as_ptr(), w("explorer.exe").as_ptr(), w(&arg).as_ptr(), null(), 1);
}
unsafe fn open_term() {
    let la = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let wt = format!("{}\\Microsoft\\WindowsApps\\wt.exe", la);
    if std::fs::symlink_metadata(&wt).is_ok() { open_user(&wt) }
    else { open_user(&format!("{}\\System32\\cmd.exe", std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()))) }
}
unsafe fn combo(keys: &[u8]) {
    for &k in keys { keybd_event(k, 0, 0, 0) }
    for &k in keys.iter().rev() { keybd_event(k, 0, 2, 0) }
}
unsafe fn action(a: &mut App, i: usize) {
    if i == 0 { if a.menu_open { menu_hide() } else { menu_show() } return }
    if a.menu_open { menu_hide() }
    match i {
        1 => combo(&[0x5B, 0x44]),        // Win+D  : afficher le bureau
        2 => combo(&[0x5B, 0x09]),        // Win+Tab: vue des tâches
        3 => open_user("shell:Downloads"),
        4 => combo(&[0x5B, 0x56]),        // Win+V  : historique du presse-papiers
        5 => combo(&[0x5B, 0x10, 0x53]),  // Win+Shift+S : capture d'écran
        6 => open_user("shell:RecycleBinFolder"),
        7 => open_term(),
        _ => open_user("ms-settings:"),
    }
}

// ============================== Barre ==============================
unsafe fn render_bar() {
    let a = app(); let s = a.s;
    let mut c = Canvas { p: a.bar.bits, w: a.bar.w, h: a.bar.h }; c.clear();
    let (bx, by, bw, bh) = (MX * s, TOPR * s, a.barw * s, BARH * s);
    c.fill_rr(bx, by, bw, bh, RAD * s, BG);
    c.stroke_rr(bx + 0.5, by + 0.5, bw - 1.0, bh - 1.0, RAD * s - 0.5, 1.0, BORDER);
    let cy0 = by + bh / 2.0;
    for sx in a.sepx { c.fill_rr(bx + sx * s, cy0 - 12.0 * s, s.max(1.0), 24.0 * s, 0.0, SEPC) }
    for i in 0..NB {
        let t = a.anim[i]; let sc = 1.0 + 0.28 * t;
        let cx = bx + (a.slot[i] + BTN / 2.0) * s; let cy = cy0 - t * 3.0 * s;
        let half = BTN / 2.0 * s * sc;
        c.fill_rr(cx - half, cy - half, 2.0 * half, 2.0 * half, 12.0 * s * sc, lerp(BTNC, BTNH, t));
        icon(&mut c, i, cx, cy, 22.0 / 24.0 * s * sc);
    }
    push(&a.bar, a.bx, a.by);
}
fn bar_hit(a: &App, x: i32, y: i32) -> isize {
    let lx = x as f32 / a.s - MX; let ly = y as f32 / a.s - TOPR;
    if ly < -8.0 || ly > BARH + 2.0 { return -1 }
    for i in 0..NB { if lx >= a.slot[i] - GAP / 2.0 && lx < a.slot[i] + BTN + GAP / 2.0 { return i as isize } }
    -1
}
unsafe fn start_anim(a: &mut App) { if !a.timer { SetTimer(a.bar.hwnd, 1, 16, 0); a.timer = true } }
unsafe fn track(h: isize) { let mut t = TRACKMOUSEEVENT { cb_size: size_of::<TRACKMOUSEEVENT>() as u32, flags: 2, hwnd: h, hover_time: 0 }; TrackMouseEvent(&mut t); }

unsafe extern "system" fn bar_proc(h: isize, m: u32, wp: usize, lp: isize) -> isize {
    if APP.is_null() { return DefWindowProcW(h, m, wp, lp) }
    let a = app();
    let (x, y) = ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32);
    match m {
        0x21 => 3, // WM_MOUSEACTIVATE -> MA_NOACTIVATE : ne jamais voler le focus
        0x200 => {
            if !a.tracking { track(h); a.tracking = true }
            let i = bar_hit(a, x, y);
            if i != a.hover { a.hover = i; start_anim(a) }
            0
        }
        0x2A3 => { a.tracking = false; a.hover = -1; start_anim(a); 0 }
        0x202 => { let i = bar_hit(a, x, y); if i >= 0 { action(a, i as usize) } 0 }
        0x113 => {
            if wp == 1 {
                let mut busy = false;
                for i in 0..NB {
                    let tg = if i as isize == a.hover || (i == 0 && a.menu_open) { 1.0 } else { 0.0 };
                    let d = tg - a.anim[i];
                    if d.abs() < 0.01 { a.anim[i] = tg } else { a.anim[i] += d * 0.35; busy = true }
                }
                render_bar();
                if !busy { KillTimer(h, 1); a.timer = false }
            } else if wp == 2 { // garde-fou lent : si Explorer réaffiche sa barre, on la recache
                let tb = FindWindowW(w("Shell_TrayWnd").as_ptr(), null());
                if tb != 0 && IsWindowVisible(tb) != 0 { ShowWindow(tb, 0); }
            }
            0
        }
        WM_APP => { if wp == 1 && a.reserve { appbar_setup(a, false) } 0 }
        0x312 => { if wp == 1 { if a.menu_open { menu_hide() } else { menu_show() } } 0 } // touche F24 (= Win remappée)
        WM_FREE => { if !a.menu_open { menu_free() } 0 }
        0x7E => { place(a); if a.reserve { appbar_setup(a, false) } render_bar(); 0 }
        0x16 => { if wp != 0 { cleanup() } 0 }
        _ if m == a.tbmsg => { hide_tb(a); if a.reserve { appbar_setup(a, true) } 0 } // Explorer a redémarré
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

// ============================== Menu démarrer ==============================
unsafe fn scan(dir: &[u16], out: &mut Vec<Entry>) {
    let mut pat = dir.to_vec(); pat.extend("\\*".encode_utf16()); pat.push(0);
    let mut fd: WIN32_FIND_DATAW = zeroed();
    let h = FindFirstFileW(pat.as_ptr(), &mut fd);
    if h == -1 { return }
    loop {
        let n = fd.name.iter().position(|&c| c == 0).unwrap_or(260);
        let name = &fd.name[..n];
        let mut full = dir.to_vec(); full.push(92); full.extend_from_slice(name);
        if fd.attrs & 0x10 != 0 {
            if name != [46u16].as_slice() && name != [46u16, 46].as_slice() { scan(&full, out) }
        } else if n > 4 && String::from_utf16_lossy(&name[n - 4..]).eq_ignore_ascii_case(".lnk") {
            let nm = String::from_utf16_lossy(&name[..n - 4]);
            let ln = nm.to_lowercase();
            if !ln.contains("uninstall") && !ln.contains("désinstall") {
                full.push(0);
                out.push(Entry { name: nm, lname: ln, path: full });
            }
        }
        if FindNextFileW(h, &mut fd) == 0 { break }
    }
    FindClose(h);
}
unsafe fn load_entries(a: &mut App) {
    for p in ["%ProgramData%\\Microsoft\\Windows\\Start Menu\\Programs", "%AppData%\\Microsoft\\Windows\\Start Menu\\Programs"] {
        let src = w(p); let mut buf = [0u16; 520];
        let n = ExpandEnvironmentStringsW(src.as_ptr(), buf.as_mut_ptr(), 520) as usize;
        if n > 1 && n <= 520 { scan(&buf[..n - 1], &mut a.entries) }
    }
    a.entries.sort_by(|x, y| x.lname.cmp(&y.lname));
    a.entries.dedup_by(|x, y| x.lname == y.lname);
    a.loaded = true;
}
fn refilter(a: &mut App) {
    a.shown.clear(); let f = a.filter.to_lowercase();
    for (i, e) in a.entries.iter().enumerate() { if f.is_empty() || e.lname.contains(&f) { a.shown.push(i) } }
}
unsafe fn render_menu() {
    let a = app(); let s = a.s;
    let (mbits, mw, mh) = match &a.menu { Some(m) => (m.bits, m.w, m.h), None => return };
    let mut c = Canvas { p: mbits, w: mw, h: mh }; c.clear();
    let (fw, fh) = (mw as f32, mh as f32);
    c.fill_rr(0.0, 0.0, fw, fh, 22.0 * s, BG);
    c.stroke_rr(0.5, 0.5, fw - 1.0, fh - 1.0, 22.0 * s, 1.0, BORDER);
    // champ de recherche
    c.fill_rr(20.0 * s, 20.0 * s, 400.0 * s, 44.0 * s, 12.0 * s, BTNC);
    let ic = Ico { ox: 34.0 * s, oy: 32.0 * s, k: 0.8 * s, col: DIM };
    ic.ring(&mut c, 11.0, 11.0, 6.0); ic.l(&mut c, (15.5, 15.5), (21.0, 21.0));
    let mut cx = 58.0 * s;
    if a.filter.is_empty() {
        text(&mut c, "Rechercher une application", 62.0 * s, 20.0 * s, 346.0 * s, 44.0 * s, DIM, 0, 0);
    } else {
        text(&mut c, &a.filter, 58.0 * s, 20.0 * s, 350.0 * s, 44.0 * s, 0xFFF2F2F4, 0, 0);
        cx += (text_w(&a.filter, 0) as f32 + 1.0).min(348.0 * s);
    }
    if a.caret { c.fill_rr(cx, 31.0 * s, (1.6 * s).max(1.0), 22.0 * s, 0.0, 0xFFF2F2F4) } // curseur de saisie
    // liste
    for r in 0..ROWS {
        let idx = a.scroll + r; if idx >= a.shown.len() { break }
        let y = (LY + r as f32 * ROWH) * s; let e = &a.entries[a.shown[idx]];
        let hi = a.mh == r as i32 || (a.mh < 0 && !a.filter.is_empty() && r == 0);
        if hi { c.fill_rr(14.0 * s, y, 412.0 * s, (ROWH - 2.0) * s, 10.0 * s, BTNC) }
        c.fill_rr(22.0 * s, y + 7.0 * s, 28.0 * s, 28.0 * s, 8.0 * s, 0xFF3A3B42);
        let ch: String = e.name.chars().next().map(|q| q.to_uppercase().to_string()).unwrap_or_default();
        text(&mut c, &ch, 22.0 * s, y + 7.0 * s, 28.0 * s, 28.0 * s, ICON, 0, 1);
        text(&mut c, &e.name, 62.0 * s, y, 350.0 * s, (ROWH - 2.0) * s, 0xFFEDEDEF, 0, 0);
    }
    let lh = ROWH * ROWS as f32; let n = a.shown.len();
    if n > ROWS {
        let th = (lh * ROWS as f32 / n as f32).max(24.0);
        let ty = LY + (lh - th) * a.scroll as f32 / (n - ROWS) as f32;
        c.fill_rr(430.0 * s, ty * s, 3.0 * s, th * s, 1.5 * s, 0x66FFFFFF);
    }
    // boutons du bas
    let by = (LY + lh + 18.0) * s;
    let labels = ["Verrouiller", "Redémarrer", "Éteindre", "Quitter"];
    for k in 0..4usize {
        let x = (20.0 + k as f32 * 102.0) * s;
        let hov = a.mh == 100 + k as i32; let conf = a.confirm == k as i32;
        c.fill_rr(x, by, 94.0 * s, 44.0 * s, 12.0 * s, if hov || conf { BTNH } else { BTNC });
        text(&mut c, if conf { "Confirmer ?" } else { labels[k] }, x, by, 94.0 * s, 44.0 * s, ICON, 1, 1);
    }
    if let Some(m) = &a.menu { push(m, a.mx, a.my) }
}
fn menu_hit(a: &App, x: i32, y: i32) -> i32 {
    let lx = x as f32 / a.s; let ly = y as f32 / a.s; let lh = ROWH * ROWS as f32;
    if ly >= LY && ly < LY + lh && lx >= 14.0 && lx < MW - 14.0 {
        let r = ((ly - LY) / ROWH) as i32;
        return if a.scroll + (r as usize) < a.shown.len() { r } else { -1 };
    }
    let by = LY + lh + 18.0;
    if ly >= by && ly < by + 44.0 && lx >= 20.0 {
        let k = ((lx - 20.0) / 102.0) as i32;
        if k < 4 && (lx - 20.0) - k as f32 * 102.0 < 94.0 { return 100 + k }
    }
    -1
}
unsafe fn menu_show() {
    let a = app();
    menu_free(); // repart d'un état propre
    let hm = CreateWindowExW(0x80 | 8 | 0x80000, w("CxMenu").as_ptr(), null(), 0x8000_0000, 0, 0, 1, 1, 0, 0,
                             GetModuleHandleW(null()), null());
    a.menu = Some(mk_surf(hm, a.mpw, a.mph));
    text_init(a.s, a.mpw);
    load_entries(a);
    a.filter.clear(); refilter(a); a.scroll = 0; a.mh = -1; a.confirm = -1; a.mtrack = false; a.caret = true;
    a.menu_open = true; render_menu();
    ShowWindow(hm, 5); SetForegroundWindow(hm); SetTimer(hm, 3, 530, 0); start_anim(a);
}
unsafe fn menu_hide() {
    let a = app(); if !a.menu_open { return }
    a.menu_open = false;
    if let Some(m) = &a.menu { ShowWindow(m.hwnd, 0); }
    start_anim(a);
    PostMessageW(a.bar.hwnd, WM_FREE, 0, 0); // destruction différée (jamais depuis son propre wndproc)
}
// Détruit tout ce que le menu occupe : fenêtre, bitmap, polices, liste des apps.
unsafe fn menu_free() {
    let a = app();
    if let Some(m) = a.menu.take() { DestroyWindow(m.hwnd); DeleteDC(m.dc); DeleteObject(m.bm); }
    text_free();
    a.entries = Vec::new(); a.shown = Vec::new(); a.filter = String::new(); a.loaded = false;
    trim();
}
unsafe fn launch(a: &mut App, i: usize) {
    { let p = &a.entries[i].path; open_user(&String::from_utf16_lossy(&p[..p.len() - 1])); }
    menu_hide();
}
unsafe extern "system" fn menu_proc(h: isize, m: u32, wp: usize, lp: isize) -> isize {
    if APP.is_null() { return DefWindowProcW(h, m, wp, lp) }
    let a = app();
    let (x, y) = ((lp & 0xFFFF) as u16 as i16 as i32, ((lp >> 16) & 0xFFFF) as u16 as i16 as i32);
    match m {
        6 => { if wp & 0xFFFF == 0 { menu_hide() } DefWindowProcW(h, m, wp, lp) } // clic ailleurs -> fermer
        0x113 => { if wp == 3 && a.menu_open { a.caret = !a.caret; render_menu() } 0 }
        0x200 => {
            if !a.mtrack { track(h); a.mtrack = true }
            let i = menu_hit(a, x, y);
            if i != a.mh {
                a.mh = i;
                if a.confirm >= 0 && i != 100 + a.confirm { a.confirm = -1 }
                render_menu();
            }
            0
        }
        0x2A3 => { a.mtrack = false; a.mh = -1; a.confirm = -1; render_menu(); 0 }
        0x202 => {
            let i = menu_hit(a, x, y);
            if (0..100).contains(&i) { let k = a.shown[a.scroll + i as usize]; launch(a, k) }
            else if i >= 100 {
                match i - 100 {
                    0 => { LockWorkStation(); menu_hide() }
                    k @ (1 | 2) => {
                        if a.confirm == k { open("shutdown.exe", Some(if k == 1 { "/r /t 0" } else { "/s /t 0" }), 0); }
                        else { a.confirm = k; render_menu() }
                    }
                    _ => { cleanup(); PostQuitMessage(0) }
                }
            }
            0
        }
        0x20A => {
            let d = ((wp >> 16) & 0xFFFF) as u16 as i16 as i32;
            let mx = a.shown.len().saturating_sub(ROWS) as i32;
            a.scroll = (a.scroll as i32 - d / 120 * 3).clamp(0, mx) as usize;
            render_menu(); 0
        }
        0x102 => {
            match wp as u32 {
                8 => { a.filter.pop(); }
                13 => { if let Some(&k) = a.shown.first() { launch(a, k) } return 0 }
                27 => { menu_hide(); return 0 }
                c if c >= 32 => { if let Some(ch) = char::from_u32(c) { a.filter.push(ch) } }
                _ => {}
            }
            a.caret = true; SetTimer(h, 3, 530, 0);
            refilter(a); a.scroll = 0; render_menu(); 0
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

// ============================== main ==============================
unsafe fn reg(name: &[u16], p: unsafe extern "system" fn(isize, u32, usize, isize) -> isize, inst: isize, cur: isize) {
    let c = WNDCLASSEXW {
        cb_size: size_of::<WNDCLASSEXW>() as u32, style: 0, lpfn_wnd_proc: Some(p), cb_cls_extra: 0, cb_wnd_extra: 0,
        h_instance: inst, h_icon: 0, h_cursor: cur, hbr_background: 0, lpsz_menu_name: null(),
        lpsz_class_name: name.as_ptr(), h_icon_sm: 0,
    };
    RegisterClassExW(&c);
}

// ============================== Remap touche Windows -> F24 ==============================
const KEYK: &str = "SYSTEM\\CurrentControlSet\\Control\\Keyboard Layout";
// Scancode Map : LWin (E0 5B) et RWin (E0 5C) -> F24 (0x76)
const MAP: [u8; 24] = [0, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 0x76, 0, 0x5B, 0xE0, 0x76, 0, 0x5C, 0xE0, 0, 0, 0, 0];

unsafe fn reg_open(root: isize, sub: &str) -> Option<isize> {
    let mut k = 0isize;
    if RegCreateKeyExW(root, w(sub).as_ptr(), 0, null(), 0, 0x2001F, null(), &mut k, null_mut()) == 0 { Some(k) } else { None }
}
unsafe fn remap(enable: bool) -> bool {
    let k = match reg_open(HKLM, KEYK) { Some(k) => k, None => return false };
    let name = w("Scancode Map");
    let r = if enable { RegSetValueExW(k, name.as_ptr(), 0, 3, MAP.as_ptr(), 24) } else { RegDeleteValueW(k, name.as_ptr()) };
    RegCloseKey(k);
    r == 0 || (!enable && r == 2) // 2 = valeur déjà absente
}
unsafe fn setup_done() -> bool {
    let k = match reg_open(HKCU, "Software\\CorexTaskbar") { Some(k) => k, None => return false };
    let (mut v, mut ty, mut len) = (0u32, 0u32, 4u32);
    let r = RegQueryValueExW(k, w("Setup").as_ptr(), null_mut(), &mut ty, &mut v as *mut u32 as *mut u8, &mut len);
    RegCloseKey(k); r == 0
}
unsafe fn set_done() {
    if let Some(k) = reg_open(HKCU, "Software\\CorexTaskbar") {
        let v = 1u32; RegSetValueExW(k, w("Setup").as_ptr(), 0, 4, &v as *const u32 as *const u8, 4); RegCloseKey(k);
    }
}
unsafe fn is_elevated() -> bool {
    let mut tok = 0isize;
    if OpenProcessToken(GetCurrentProcess(), 8, &mut tok) == 0 { return false }
    let (mut e, mut ret) = (0u32, 0u32);
    let r = GetTokenInformation(tok, 20, &mut e as *mut u32 as *mut u8, 4, &mut ret); // TokenElevation
    CloseHandle(tok); r != 0 && e != 0
}
// Une instance admin est déjà là ? (un process non élevé n'a pas accès au mutex -> erreur 5 = "existe")
unsafe fn already_running() -> bool {
    let h = OpenMutexW(0x10_0000, 0, w("Local\\CorexTaskbar").as_ptr());
    if h != 0 { CloseHandle(h); true } else { GetLastError() == 5 }
}
// Démarrage auto : tâche planifiée "à l'ouverture de session" avec privilèges maximum
// (pas de fenêtre UAC à chaque démarrage, pas de limite de 3 jours, ok sur batterie).
fn autostart(enable: bool) -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    if !enable {
        return Command::new("schtasks").args(["/Delete", "/TN", "CorexTaskbar", "/F"]).creation_flags(0x0800_0000)
            .status().map_or(false, |s| s.success());
    }
    let exe = match std::env::current_exe() { Ok(p) => p, Err(_) => return false };
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let user = format!("{}\\{}", std::env::var("USERDOMAIN").unwrap_or_default(), std::env::var("USERNAME").unwrap_or_default());
    let xml = format!(r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{u}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{u}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{c}</Command></Exec></Actions>
</Task>"#, u = esc(&user), c = esc(&exe.to_string_lossy()));
    let mut bytes = vec![0xFFu8, 0xFE]; // BOM UTF-16 LE (schtasks /XML l'exige)
    for u in xml.encode_utf16() { bytes.extend_from_slice(&u.to_le_bytes()) }
    let tmp = std::env::temp_dir().join("corex-taskbar-task.xml");
    if std::fs::write(&tmp, &bytes).is_err() { return false }
    let ok = Command::new("schtasks").args(["/Create", "/TN", "CorexTaskbar", "/XML"]).arg(&tmp).arg("/F")
        .creation_flags(0x0800_0000).status().map_or(false, |s| s.success());
    let _ = std::fs::remove_file(&tmp);
    ok
}
unsafe fn info(msg: &str) { MessageBoxW(0, w(msg).as_ptr(), w("Corex Taskbar").as_ptr(), 0x40 | 0x1_0000); }

unsafe fn first_run_dialog() {
    let txt = "Corex Taskbar va :\n\n\
•  démarrer automatiquement avec Windows (tâche planifiée « CorexTaskbar », sans fenêtre UAC à chaque démarrage ; pour la retirer : remove_autostart.bat) ;\n\
•  tourner en administrateur : c'est nécessaire pour que la touche Windows ouvre ton menu même quand le Gestionnaire des tâches ou une autre app admin est au premier plan.\n\n\
Elle propose aussi de remapper la touche Windows en F24 (valeur « Scancode Map » dans HKLM\\SYSTEM\\CurrentControlSet\\Control\\Keyboard Layout) :\n\n\
•  Windows n'ouvrira plus son menu Démarrer avec cette touche : l'app écoute F24 et ouvre le sien.\n\
•  Un redémarrage du PC est nécessaire pour l'activer.\n\
•  Les raccourcis clavier Win+… (Win+E, Win+R, etc.) ne marcheront plus au clavier (les boutons de la barre, eux, marchent toujours).\n\
•  Pour annuler : lance restore_win_key.bat en administrateur, puis redémarre.\n\n\
Si tu réponds Non, la touche Windows n'est pas modifiée : utilise le bouton Démarrer de la barre.\n\n\
Activer le remap de la touche Windows ?";
    let r = MessageBoxW(0, w(txt).as_ptr(), w("Corex Taskbar : première utilisation").as_ptr(), 4 | 0x20 | 0x1_0000 | 0x4_0000);
    set_done();
    autostart(true);
    if r == 6 { // IDYES
        if remap(true) { info("La touche Windows est remappée sur F24.\n\nRedémarre le PC pour l'activer.\nPour annuler : restore_win_key.bat (en administrateur).") }
        else { info("Échec du remap de la touche Windows.") }
    }
}

fn main() {
    unsafe {
        let args: Vec<String> = std::env::args().collect();
        let has = |f: &str| args.iter().any(|x| x == f);
        let helper = has("--remap") || has("--unremap") || has("--autostart") || has("--no-autostart");

        // Élevation : sans ça, Windows (UIPI) bloque la touche F24 quand une fenêtre admin a le focus.
        if !is_elevated() {
            if !helper && already_running() { return }
            let params = args.iter().skip(1).map(|a| format!("\"{}\"", a)).collect::<Vec<_>>().join(" ");
            if let Ok(exe) = std::env::current_exe() {
                if ShellExecuteW(0, w("runas").as_ptr(), w(&exe.to_string_lossy()).as_ptr(), w(&params).as_ptr(), null(), 1) > 32 { return }
            }
            // UAC refusée : on continue sans élevation (F24 ne marchera pas au-dessus des fenêtres admin)
        }

        if helper {
            let (ok, msg) = if has("--remap") { (remap(true), "La touche Windows est remappée sur F24.\n\nRedémarre le PC pour l'activer.") }
                else if has("--unremap") { (remap(false), "La touche Windows est restaurée.\n\nRedémarre le PC pour que ce soit actif.") }
                else if has("--autostart") { (autostart(true), "Démarrage automatique activé.") }
                else { (autostart(false), "Démarrage automatique supprimé.") };
            info(if ok { msg } else { "Échec : il faut les droits administrateur." });
            return;
        }

        let _mutex = CreateMutexW(null(), 0, w("Local\\CorexTaskbar").as_ptr());
        if _mutex == 0 || GetLastError() == 183 { return } // déjà lancée
        if (!setup_done() || has("--setup")) && is_elevated() { first_run_dialog(); }
        let reserve = has("--reserve"); // sinon : barre flottante, rien n'est réservé sur les côtés

        SetProcessDPIAware();
        let dc = GetDC(0); let s = GetDeviceCaps(dc, 88) as f32 / 96.0; ReleaseDC(0, dc);
        let inst = GetModuleHandleW(null()); let cur = LoadCursorW(0, 32512);
        let (cb, cm) = (w("CxBar"), w("CxMenu"));
        reg(&cb, bar_proc, inst, cur); reg(&cm, menu_proc, inst, cur);
        // TOOLWINDOW | TOPMOST | NOACTIVATE | LAYERED
        let hb = CreateWindowExW(0x80 | 8 | 0x0800_0000 | 0x80000, cb.as_ptr(), null(), 0x8000_0000, 0, 0, 1, 1, 0, 0, inst, null());

        // layout logique
        let mut x = PAD; let mut slot = [0f32; NB]; let mut sepx = [0f32; 2]; let mut si = 0;
        for &it in ITEMS.iter() {
            if it >= 0 { slot[it as usize] = x; x += BTN + GAP } else { sepx[si] = x; si += 1; x += 1.0 + GAP }
        }
        let barw = x - GAP + PAD;
        let bar = mk_surf(hb, ((barw + 2.0 * MX) * s).ceil() as i32, ((BARH + TOPR) * s).ceil() as i32);

        let tbmsg = RegisterWindowMessageW(w("TaskbarCreated").as_ptr());
        ChangeWindowMessageFilterEx(hb, tbmsg, 1, null_mut()); // Explorer (non admin) doit pouvoir nous prévenir malgré l'élevation
        let boxed = Box::new(App {
            s, bar, menu: None, mpw: (MW * s).ceil() as i32, mph: (MH * s).ceil() as i32, caret: false, reserve,
            bx: 0, by: 0, mx: 0, my: 0, barw, slot, sepx, anim: [0.0; NB], hover: -1,
            tracking: false, timer: false, menu_open: false, mtrack: false, entries: Vec::new(), loaded: false,
            filter: String::new(), shown: Vec::new(), scroll: 0, mh: -1, confirm: -1, saved: false, old_state: 0,
            tbmsg, done: false,
        });
        APP = Box::into_raw(boxed);
        let a = app();
        place(a); hide_tb(a); if reserve { appbar_setup(a, true) }
        render_bar(); ShowWindow(hb, 8);
        RegisterHotKey(hb, 1, 0, 0x87); // VK_F24 (la touche Windows une fois remappée)
        SetTimer(hb, 2, 2000, 0);
        trim();

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageW(&msg); }
        cleanup();
    }
}
