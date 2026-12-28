use crate::gp::*;
use crate::theme::{self, Theme};
use crate::{app, paper};
use std::mem::ManuallyDrop;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_MOUSELEAVE: u32 = 0x02A3;

pub struct Surface {
    pub w: i32,
    pub h: i32,
    pub bits: *mut u32,
    hbm: HBITMAP,
    pub dc: HDC,
    old: HGDIOBJ,
    pub g: ManuallyDrop<Gfx>,
    bmp: ManuallyDrop<Bmp>,
}

impl Surface {
    pub fn new(w: i32, h: i32, text_hint: i32) -> Surface {
        unsafe {
            let bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let hbm = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let dc = CreateCompatibleDC(None);
            let old = SelectObject(dc, hbm.into());
            let bmp = Bmp::over(w, h, bits as *mut u8);
            let g = bmp.gfx();
            g.quality(text_hint);
            Surface { w, h, bits: bits as *mut u32, hbm, dc, old, g: ManuallyDrop::new(g), bmp: ManuallyDrop::new(bmp) }
        }
    }

    pub fn save_png(&self, path: &str) {
        self.bmp.save_png(path);
    }

    pub fn px(&self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, (self.w * self.h) as usize) }
    }

    pub fn blit(&self, hdc: HDC) {
        unsafe {
            let _ = BitBlt(hdc, 0, 0, self.w, self.h, Some(self.dc), 0, 0, SRCCOPY);
        }
    }

    pub fn layered(&self, hwnd: HWND, x: i32, y: i32, alpha: u8) {
        unsafe {
            let (pd, sz, ps) = (POINT { x, y }, SIZE { cx: self.w, cy: self.h }, POINT { x: 0, y: 0 });
            let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: 1 };
            let _ = UpdateLayeredWindow(hwnd, None, Some(&pd), Some(&sz), Some(self.dc), Some(&ps), COLORREF(0), Some(&bf), ULW_ALPHA);
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            ManuallyDrop::drop(&mut self.g);
            ManuallyDrop::drop(&mut self.bmp);
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.hbm.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Img {
    pub bmp: ManuallyDrop<Bmp>,
    pub px: Vec<u32>,
}

impl Img {
    pub fn new(mut px: Vec<u32>, w: i32, h: i32) -> Img {
        let bmp = Bmp::over(w, h, px.as_mut_ptr() as *mut u8);
        Img { bmp: ManuallyDrop::new(bmp), px }
    }
}

impl Drop for Img {
    fn drop(&mut self) {
        unsafe { ManuallyDrop::drop(&mut self.bmp) };
    }
}

pub fn k() -> f32 {
    app().dpi / 96.0
}

pub fn hinst() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).unwrap().into() }
}

pub fn skin(h: HWND, t: &Theme) {
    unsafe {
        let v = [(20, t.bg.dark() as u32), (35, t.bg.colorref()), (36, t.title.colorref()), (34, t.border.colorref())];
        for (a, mut x) in v {
            let _ = DwmSetWindowAttribute(h, windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(a), &mut x as *mut u32 as *const _, 4);
        }
    }
}

pub fn app_icon(px: i32) -> HICON {
    unsafe {
        let h = LoadImageW(Some(hinst()), PCWSTR(1 as *const u16), IMAGE_ICON, px, px, LR_DEFAULTCOLOR | LR_SHARED).unwrap();
        HICON(h.0)
    }
}

pub fn lo(l: LPARAM) -> i32 {
    (l.0 & 0xFFFF) as i16 as i32
}
pub fn hi(l: LPARAM) -> i32 {
    ((l.0 >> 16) & 0xFFFF) as i16 as i32
}

fn text_font(k: f32) -> Font {
    Font::new("Segoe UI Semibold", 13.33 * k, 0)
}

fn bg_fill(s: &Surface, t: &Theme, seed: i32, cache: &mut Option<Img>) {
    if t.tex != 0 {
        if cache.as_ref().map_or(true, |c| c.px.len() != (s.w * s.h) as usize) {
            *cache = Some(Img::new(paper::make(t.tex, s.w, s.h, seed, k(), 0.0), s.w, s.h));
        }
        s.px().copy_from_slice(&cache.as_ref().unwrap().px);
    } else {
        s.g.clear(t.bg.argb(255));
    }
}

fn client(h: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        let _ = GetClientRect(h, &mut r);
    }
    (r.right, r.bottom)
}

pub struct Popup {
    pub hwnd: HWND,
    items: Vec<String>,
    checked: Vec<bool>,
    bold: i32,
    pub tag: i32,
    hot: i32,
    w: i32,
    h: i32,
    ih: f32,
    pad: f32,
    margin: f32,
    paper: Option<Img>,
}

pub fn popup_show(items: &[&str], checked: Vec<bool>, bold: i32, tag: i32, x: i32, y: i32, min_w: i32) {
    close_popup();
    let a = app();
    let k = k();
    let f = text_font(k);
    let margin = if checked.is_empty() { 10.0 * k } else { 26.0 * k };
    let mut tw = 0f32;
    for s in items {
        tw = tw.max(a.mg.measure(s, &f, None));
    }
    let w = ((tw + margin + 18.0 * k) as i32).max(min_w);
    let ih = 28.0 * k;
    let pad = ((3.0 + a.th.frame) * k).round();
    let h = (ih * items.len() as f32 + 2.0 * pad) as i32 + 2;
    let (mut px, mut py) = (x, y);
    unsafe {
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut mi);
        if px + w > mi.rcWork.right {
            px = mi.rcWork.right - w;
        }
        if py + h > mi.rcWork.bottom {
            py = (y - h).max(mi.rcWork.top);
        }
        static REG: std::sync::Once = std::sync::Once::new();
        REG.call_once(|| register(w!("SOPopup"), popup_proc, 0));
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("SOPopup"),
            w!(""),
            WS_POPUP,
            px,
            py,
            w,
            h,
            None,
            None,
            Some(hinst()),
            None,
        )
        .unwrap();
        a.popup = Some(Box::new(Popup { hwnd, items: items.iter().map(|s| s.to_string()).collect(), checked, bold, tag, hot: -1, w, h, ih, pad, margin, paper: None }));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetCapture(hwnd);
    }
}

pub fn close_popup() {
    if let Some(p) = app().popup.take() {
        unsafe {
            let _ = ReleaseCapture();
            let _ = DestroyWindow(p.hwnd);
        }
    }
}

pub fn register(name: PCWSTR, proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT, style: u32) {
    unsafe {
        let wc = WNDCLASSW {
            style: WNDCLASS_STYLES(style),
            lpfnWndProc: Some(proc),
            hInstance: hinst(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
            hIcon: app_icon(32),
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&wc);
    }
}

unsafe extern "system" fn popup_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let a = app();
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            if let Some(p) = a.popup.as_mut() {
                let k = k();
                let t = a.th;
                let s = Surface::new(p.w, p.h, 4);
                bg_fill(&s, t, 31, &mut p.paper);
                let f = text_font(k);
                let fb = Font::new("Segoe UI Semibold", 13.33 * k, 1);
                for (i, it) in p.items.iter().enumerate() {
                    let y = 1.0 + p.pad + i as f32 * p.ih;
                    if p.hot == i as i32 {
                        let inset = p.pad + 1.0;
                        let r = rf(inset, y, p.w as f32 - 2.0 * inset, p.ih);
                        s.g.fill_path(&Brush::solid(t.bg.mix(t.title, 0.18).argb(255)), &Path::round(r, if a.cfg.rounded { 3.0 * k } else { 0.0 }));
                    }
                    let col = Brush::solid(t.title.argb(255));
                    let fo = if p.bold == i as i32 { &fb } else { &f };
                    s.g.text(it, fo, p.margin, y + (p.ih - fo.height(&s.g)) / 2.0, &col, None);
                    if p.checked.get(i) == Some(&true) {
                        let pen = Pen::new(t.accent.argb(255), 2.2 * k).round();
                        let (cx, cy) = (9.0 * k, y + p.ih / 2.0);
                        s.g.lines(&pen, &[pf(cx, cy), pf(cx + 4.0 * k, cy + 4.0 * k), pf(cx + 11.0 * k, cy - 4.0 * k)]);
                    }
                }
                let pen = Pen::new(t.border.argb(255), 1.0);
                s.g.draw_path(&pen, &Path::rect(rf(0.5, 0.5, p.w as f32 - 1.0, p.h as f32 - 1.0)));
                s.blit(dc);
            }
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            if let Some(p) = a.popup.as_mut() {
                let (x, y) = (lo(lp), hi(lp));
                let hot = if x >= 0 && x < p.w && y as f32 >= 1.0 + p.pad && (y as f32) < p.h as f32 - 1.0 - p.pad { ((y as f32 - 1.0 - p.pad) / p.ih) as i32 } else { -1 };
                if hot != p.hot {
                    p.hot = hot;
                    let _ = InvalidateRect(Some(h), None, false);
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
            let (x, y) = (lo(lp), hi(lp));
            let mut inside = false;
            let mut pick = None;
            if let Some(p) = a.popup.as_ref() {
                inside = x >= 0 && x < p.w && y as f32 >= 1.0 + p.pad && (y as f32) < p.h as f32 - 1.0 - p.pad;
                if inside {
                    pick = Some((p.tag, ((y as f32 - 1.0 - p.pad) / p.ih) as i32));
                }
            }
            if m == WM_LBUTTONUP && !inside || m == WM_LBUTTONDOWN && inside {
                return LRESULT(0);
            }
            close_popup();
            if m == WM_LBUTTONUP {
                if let Some((t, i)) = pick {
                    a.on_popup(t, i);
                }
            }
            LRESULT(0)
        }
        WM_CAPTURECHANGED => {
            if lp.0 != h.0 as isize {
                if let Some(p) = a.popup.as_ref() {
                    if p.hwnd == h {
                        close_popup();
                    }
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum K {
    Head,
    Combo,
    Slider,
    Check,
    Button,
}

pub struct Ctl {
    k: K,
    id: &'static str,
    label: &'static str,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    lx: f32,
    ly: f32,
}

pub struct Settings {
    pub hwnd: HWND,
    ctl: Vec<Ctl>,
    surf: Option<Surface>,
    paper: Option<Img>,
    hot: i32,
    focus: i32,
    drag: i32,
    cw: i32,
    ch: i32,
}

const ANCHOR_KEYS: [&str; 5] = ["CENTER", "TOPLEFT", "TOPRIGHT", "BOTTOMLEFT", "BOTTOMRIGHT"];
const ANCHOR_NAMES: [&str; 5] = ["Center", "Top left", "Top right", "Bottom left", "Bottom right"];
const MODES: [&str; 3] = ["Always", "Mouseover", "Never"];

fn range(id: &str) -> (i32, i32) {
    match id {
        "opacity" => (30, 100),
        "scale" => (50, 250),
        "width" => (200, 700),
        "font" => (8, 36),
        "status" => (6, 24),
        _ => (60, 250),
    }
}

pub const SPEC_STYLES: [&str; 10] = ["Bars", "Blocks", "Dots", "Filled curve", "Line curve", "Mirrored", "Oscilloscope", "Radial", "Solid bars", "Thin lines"];

pub const SPEC_COLORS: [&str; 8] = ["Match theme", "Classic", "Green", "Blue", "Purple", "Red", "Gold", "White"];

fn options(id: &str) -> (Vec<&'static str>, usize) {
    let a = app();
    match id {
        "theme" => (theme::NAMES.to_vec(), theme::NAMES.iter().position(|n| *n == a.cfg.theme).unwrap_or(0)),
        "speccolor" => (SPEC_COLORS.to_vec(), SPEC_COLORS.iter().position(|n| *n == a.cfg.spec_color).unwrap_or(0)),
        "specstyle" => (SPEC_STYLES.to_vec(), SPEC_STYLES.iter().position(|n| *n == a.cfg.spec_style).unwrap_or(0)),
        "anchor" => (ANCHOR_NAMES.to_vec(), ANCHOR_KEYS.iter().position(|n| *n == a.cfg.anchor).unwrap_or(0)),
        _ => (MODES.to_vec(), MODES.iter().position(|n| *n == a.cfg.controls).unwrap_or(1)),
    }
}

fn get(id: &str) -> i32 {
    let c = &app().cfg;
    match id {
        "opacity" => (c.opacity * 100.0).round() as i32,
        "scale" => (c.scale * 100.0).round() as i32,
        "width" => c.width,
        "font" => c.font,
        "status" => c.status,
        "buttons" => c.buttons,
        "rounded" => c.rounded as i32,
        "locked" => c.locked as i32,
        "art" => c.art as i32,
        "artright" => c.art_right as i32,
        "spectrum" => c.spectrum as i32,
        "volume" => c.volume as i32,
        "volleft" => c.vol_left as i32,
        "minimal" => c.minimal as i32,
        "mincontrols" => c.min_controls as i32,
        "minstatus" => c.min_status as i32,
        "minvolume" => c.min_volume as i32,
        "progress" => c.progress as i32,
        "modes" => c.modes_btn as i32,
        _ => 0,
    }
}

fn set(id: &str, v: i32) {
    let a = app();
    let c = &mut a.cfg;
    let b = v != 0;
    match id {
        "opacity" => c.opacity = v as f64 / 100.0,
        "scale" => c.scale = v as f64 / 100.0,
        "width" => c.width = v,
        "font" => c.font = v,
        "status" => c.status = v,
        "buttons" => c.buttons = v,
        "rounded" => c.rounded = b,
        "locked" => c.locked = b,
        "art" => c.art = b,
        "artright" => c.art_right = b,
        "spectrum" => c.spectrum = b,
        "volume" => c.volume = b,
        "volleft" => c.vol_left = b,
        "minimal" => c.minimal = b,
        "mincontrols" => c.min_controls = b,
        "minstatus" => c.min_status = b,
        "minvolume" => c.min_volume = b,
        "progress" => c.progress = b,
        "modes" => c.modes_btn = b,
        "theme" => c.theme = theme::NAMES[v as usize].into(),
        "anchor" => {
            let key = ANCHOR_KEYS[v as usize];
            a.set_anchor(key);
            return;
        }
        "controls" => c.controls = MODES[v as usize].into(),
        "speccolor" => c.spec_color = SPEC_COLORS[v as usize].into(),
        "specstyle" => c.spec_style = SPEC_STYLES[v as usize].into(),
        _ => {}
    }
    a.changed();
}

fn enabled(id: &str) -> bool {
    let c = &app().cfg;
    match id {
        "art" | "volume" => !c.minimal,
        "artright" | "spectrum" | "speccolor" | "specstyle" => !c.minimal && c.art,
        "volleft" => !c.minimal && c.volume,
        "mincontrols" | "minstatus" | "minvolume" => c.minimal,
        _ => true,
    }
}

impl Settings {
    fn build() -> (Vec<Ctl>, f32) {
        let mut v = Vec::new();
        let mut y = 12.0f32;
        let mut col = 0.0f32;
        macro_rules! head {
            ($t:expr) => {{
                v.push(Ctl { k: K::Head, id: "", label: $t, x: 12.0 + col, y, w: 350.0, h: 20.0, lx: 0.0, ly: 0.0 });
                y += 26.0;
            }};
        }
        macro_rules! combo {
            ($l:expr, $id:expr) => {{
                v.push(Ctl { k: K::Combo, id: $id, label: $l, x: 150.0 + col, y, w: 210.0, h: 28.0, lx: 12.0 + col, ly: y + 4.0 });
                y += 32.0;
            }};
        }
        macro_rules! slider {
            ($l:expr, $id:expr) => {{
                v.push(Ctl { k: K::Slider, id: $id, label: $l, x: 150.0 + col, y: y - 2.0, w: 210.0, h: 28.0, lx: 12.0 + col, ly: y + 4.0 });
                y += 32.0;
            }};
        }
        macro_rules! check {
            ($l:expr, $id:expr, $ind:expr) => {{
                v.push(Ctl { k: K::Check, id: $id, label: $l, x: 12.0 + $ind + col, y, w: 350.0 - $ind, h: 24.0, lx: 0.0, ly: 0.0 });
                y += 26.0;
            }};
        }
        head!("Look");
        combo!("Theme", "theme");
        check!("Rounded corners", "rounded", 0.0);
        slider!("Opacity", "opacity");
        y += 8.0;
        head!("Size");
        slider!("Window size", "scale");
        slider!("Card width", "width");
        slider!("Font size", "font");
        slider!("Status text size", "status");
        y += 8.0;
        head!("Position");
        combo!("Grows from", "anchor");
        check!("Lock position", "locked", 0.0);
        let left = y;
        y = 12.0;
        col = 380.0;
        head!("Full card");
        check!("Show cover art", "art", 0.0);
        check!("On the right side", "artright", 24.0);
        check!("Spectrum instead of cover", "spectrum", 24.0);
        combo!("Spectrum style", "specstyle");
        combo!("Spectrum colour", "speccolor");
        check!("Show volume bar", "volume", 0.0);
        check!("On the left side", "volleft", 24.0);
        y += 8.0;
        head!("Minimal card");
        check!("Minimal layout", "minimal", 0.0);
        check!("Show controls", "mincontrols", 24.0);
        check!("Show status text", "minstatus", 24.0);
        check!("Show volume bar", "minvolume", 24.0);
        y += 8.0;
        head!("Playback buttons");
        combo!("Show buttons", "controls");
        slider!("Button size", "buttons");
        check!("Shuffle and repeat buttons", "modes", 0.0);
        check!("Show song progress", "progress", 0.0);
        y = y.max(left) + 8.0;
        v.push(Ctl { k: K::Button, id: "resetpos", label: "Reset position", x: 12.0, y, w: 150.0, h: 30.0, lx: 0.0, ly: 0.0 });
        v.push(Ctl { k: K::Button, id: "resetall", label: "Reset all settings", x: 172.0, y, w: 190.0, h: 30.0, lx: 0.0, ly: 0.0 });
        (v, y + 44.0)
    }

    fn focusable(&self, i: usize) -> bool {
        let c = &self.ctl[i];
        c.k != K::Head && (c.k == K::Button || c.k == K::Combo || c.k == K::Slider || enabled(c.id))
    }

    fn rect(&self, i: usize) -> RectF {
        let (c, k) = (&self.ctl[i], k());
        rf(c.x * k, c.y * k, c.w * k, c.h * k)
    }

    fn hit(&self, x: i32, y: i32) -> i32 {
        for i in 0..self.ctl.len() {
            let r = self.rect(i);
            let (fx, fy) = (x as f32, y as f32);
            if self.ctl[i].k != K::Head && fx >= r.x && fx < r.x + r.w && fy >= r.y && fy < r.y + r.h && self.focusable(i) {
                return i as i32;
            }
        }
        -1
    }

    pub fn invalidate(&mut self) {
        self.paper = None;
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
        skin(self.hwnd, app().th);
    }

    pub fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    fn paint(&mut self, dc: HDC) {
        let (k, a) = (k(), app());
        let t = a.th;
        if self.surf.as_ref().map_or(true, |s| s.w != self.cw || s.h != self.ch) {
            self.surf = Some(Surface::new(self.cw, self.ch, 4));
            self.paper = None;
        }
        let s = self.surf.as_ref().unwrap();
        bg_fill(s, t, 23, &mut self.paper);
        let g = &s.g;
        let f = text_font(k);
        let fh = Font::new("Segoe UI Semibold", 12.0 * k, 1);
        let tb = Brush::solid(t.title.argb(255));
        for (i, c) in self.ctl.iter().enumerate() {
            let r = rf(c.x * k, c.y * k, c.w * k, c.h * k);
            let en = enabled(c.id);
            let focus = self.focus == i as i32;
            let hot = self.hot == i as i32;
            match c.k {
                K::Head => {
                    g.text(&c.label.to_uppercase(), &fh, r.x, r.y, &Brush::solid(t.accent.argb(255)), None);
                    g.line(&Pen::new(t.bg.mix(t.border, 0.8).argb(255), k.max(1.0)), r.x, r.y + r.h - 1.0, r.x + r.w, r.y + r.h - 1.0);
                }
                K::Combo | K::Slider => {
                    g.text(c.label, &f, c.lx * k, c.ly * k, &tb, None);
                    if c.k == K::Slider {
                        let (mn, mx) = range(c.id);
                        let val = get(c.id);
                        let pad = 8.0 * k;
                        let (cy, gh) = (r.y + r.h / 2.0, 6.0 * k);
                        let tx = r.x + pad + ((val - mn) as f32 / (mx - mn) as f32) * (r.w - 2.0 * pad);
                        let groove = rf(r.x + pad, cy - gh / 2.0, r.w - 2.0 * pad, gh);
                        let p = Path::round(groove, gh / 2.0);
                        g.fill_path(&Brush::solid(t.bg.mix(t.title, 0.12).argb(255)), &p);
                        g.draw_path(&Pen::new(t.border.argb(255), k.max(1.0)), &p);
                        if tx - groove.x > 1.0 {
                            g.fill_path(&Brush::solid(t.accent.argb(255)), &Path::round(rf(groove.x, groove.y, tx - groove.x, gh), gh / 2.0));
                        }
                        let th = rf(tx - 6.0 * k, cy - 10.0 * k, 12.0 * k, 20.0 * k);
                        let tp = Path::round(th, 3.0 * k);
                        let hl = t.accent.mix(Col(255, 255, 255), 0.35);
                        let dk = t.accent.mix(Col(0, 0, 0), 0.35);
                        g.fill_path(&Brush::vgrad(th.x, th.y, th.y + th.h, hl.argb(255), dk.argb(255)), &tp);
                        g.draw_path(&Pen::new(if focus { t.title } else { t.border }.argb(255), k.max(1.0)), &tp);
                    } else {
                        let (items, sel) = options(c.id);
                        let rr = rf(r.x + 1.0, r.y + 1.0, r.w - 3.0, r.h - 3.0);
                        let p = Path::round(rr, 4.0 * k);
                        g.fill_path(&Brush::solid(t.bg.mix(t.title, if hot { 0.2 } else { 0.12 }).argb(255)), &p);
                        g.draw_path(&Pen::new(if hot || focus { t.accent } else { t.border }.argb(255), k.max(1.0)), &p);
                        let (ax, ay) = (r.x + r.w - 18.0 * k, r.y + r.h / 2.0);
                        g.fill_poly(&Brush::solid(t.accent.argb(255)), &[pf(ax - 5.0 * k, ay - 2.5 * k), pf(ax + 5.0 * k, ay - 2.5 * k), pf(ax, ay + 3.5 * k)]);
                        g.text(items[sel], &f, r.x + 10.0 * k, r.y + (r.h - f.height(g)) / 2.0, &tb, None);
                    }
                }
                K::Check => {
                    let bs = 16.0 * k;
                    let fg = if en { t.title } else { t.bg.mix(t.title, 0.35) };
                    let bx = rf(r.x + 1.0, r.y + (r.h - bs) / 2.0, bs, bs);
                    let p = Path::round(bx, 3.0 * k);
                    g.fill_path(&Brush::solid(t.bg.mix(t.title, 0.12).argb(255)), &p);
                    let bc = if !en { t.bg.mix(t.border, 0.6) } else if hot || focus { t.title } else { t.border };
                    g.draw_path(&Pen::new(bc.argb(255), k.max(1.0)), &p);
                    if get(c.id) != 0 {
                        let pen = Pen::new(if en { t.accent } else { fg }.argb(255), 2.4 * k).round();
                        g.lines(&pen, &[pf(bx.x + bs * 0.22, bx.y + bs * 0.52), pf(bx.x + bs * 0.43, bx.y + bs * 0.74), pf(bx.x + bs * 0.80, bx.y + bs * 0.26)]);
                    }
                    g.text(c.label, &f, r.x + bs + 10.0 * k, r.y + (r.h - f.height(g)) / 2.0, &Brush::solid(fg.argb(255)), None);
                }
                K::Button => {
                    let bgc = if self.drag == 1000 + i as i32 { t.bg.mix(t.accent, 0.4) } else if hot { t.bg.mix(t.title, 0.24) } else { t.bg.mix(t.title, 0.14) };
                    g.fill_rect(&Brush::solid(bgc.argb(255)), r.x, r.y, r.w, r.h);
                    g.draw_path(&Pen::new(t.border.argb(255), 1.0), &Path::rect(rf(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0)));
                    let tw = g.measure(c.label, &f, None);
                    g.text(c.label, &f, r.x + (r.w - tw) / 2.0, r.y + (r.h - f.height(g)) / 2.0, &tb, None);
                }
            }
        }
        s.blit(dc);
    }

    fn slider_from(&self, i: usize, x: i32) {
        let r = self.rect(i);
        let pad = 8.0 * k();
        let f = ((x as f32 - r.x - pad) / (r.w - 2.0 * pad)).clamp(0.0, 1.0);
        let (mn, mx) = range(self.ctl[i].id);
        let v = mn + (f * (mx - mn) as f32).round() as i32;
        if v != get(self.ctl[i].id) {
            set(self.ctl[i].id, v);
        }
    }

    fn open_combo(&self, i: usize) {
        let r = self.rect(i);
        let (items, sel) = options(self.ctl[i].id);
        let mut p = POINT { x: r.x as i32, y: (r.y + r.h) as i32 };
        unsafe {
            let _ = ClientToScreen(self.hwnd, &mut p);
        }
        popup_show(&items, vec![], sel as i32, 100 + i as i32, p.x, p.y, r.w as i32);
    }

    fn activate(&mut self, i: usize) {
        let id = self.ctl[i].id;
        match self.ctl[i].k {
            K::Check => {
                if enabled(id) {
                    set(id, (get(id) == 0) as i32);
                    self.redraw();
                }
            }
            K::Combo => self.open_combo(i),
            K::Button => {
                if id == "resetpos" {
                    app().reset_position();
                } else if confirm(self.hwnd, "Reset all settings", "Reset every setting and the card position to the defaults?") {
                    app().reset_all();
                }
            }
            _ => {}
        }
    }

    pub fn dump_layout(&self, path: &str) {
        let mut t = String::new();
        for (i, c) in self.ctl.iter().enumerate() {
            let r = self.rect(i);
            t += &format!("{} {} {} {} {} {}\n", c.id, c.k as i32, r.x as i32, r.y as i32, r.w as i32, r.h as i32);
        }
        let _ = std::fs::write(path, t);
    }
}

pub fn open_settings(focus: bool) {
    let a = app();
    if let Some(s) = a.settings.as_ref() {
        if focus {
            unsafe {
                let _ = SetForegroundWindow(s.hwnd);
            }
        }
        return;
    }
    let k = k();
    let (ctl, h) = Settings::build();
    let (cw, ch) = ((760.0 * k) as i32, (h * k) as i32);
    unsafe {
        static REG: std::sync::Once = std::sync::Once::new();
        REG.call_once(|| register(w!("SOSettings"), settings_proc, 0));
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let mut r = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let _ = AdjustWindowRectEx(&mut r, style, false, WINDOW_EX_STYLE(0));
        let (ww, wh) = (r.right - r.left, r.bottom - r.top);
        let (mut x, mut y) = (CW_USEDEFAULT, CW_USEDEFAULT);
        if a.game_w > 0 {
            x = a.game_cx - ww / 2;
            y = a.game_cy - wh / 2;
        }
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("SOSettings"), w!("Tavern Jukebox settings"), style, x, y, ww, wh, None, None, Some(hinst()), None).unwrap();
        let ic = app_icon(16);
        SendMessageW(hwnd, WM_SETICON, Some(WPARAM(0)), Some(LPARAM(ic.0 as isize)));
        a.settings = Some(Box::new(Settings { hwnd, ctl, surf: None, paper: None, hot: -1, focus: -1, drag: -1, cw, ch }));
        skin(hwnd, a.th);
        if let Some(p) = a.layout_file.clone() {
            a.settings.as_ref().unwrap().dump_layout(&p);
        }
        if focus {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = SetForegroundWindow(hwnd);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
}

unsafe extern "system" fn settings_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let a = app();
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            if let Some(s) = a.settings.as_mut() {
                let (cw, ch) = client(h);
                s.cw = cw;
                s.ch = ch;
                s.paint(dc);
            }
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            if let Some(s) = a.settings.as_mut() {
                let (x, y) = (lo(lp), hi(lp));
                if s.drag >= 0 && s.drag < 1000 {
                    s.slider_from(s.drag as usize, x);
                    s.redraw();
                    return LRESULT(0);
                }
                let hot = s.hit(x, y);
                if hot != s.hot {
                    s.hot = hot;
                    s.redraw();
                    let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            if let Some(s) = a.settings.as_mut() {
                s.hot = -1;
                s.redraw();
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            if let Some(s) = a.settings.as_mut() {
                let i = s.hit(lo(lp), hi(lp));
                if i >= 0 {
                    s.focus = i;
                    let iu = i as usize;
                    match s.ctl[iu].k {
                        K::Slider => {
                            s.drag = i;
                            SetCapture(h);
                            s.slider_from(iu, lo(lp));
                        }
                        K::Button => s.drag = 1000 + i,
                        _ => s.activate(iu),
                    }
                    if let Some(s) = a.settings.as_ref() {
                        s.redraw();
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(s) = a.settings.as_mut() {
                let d = s.drag;
                s.drag = -1;
                if d >= 0 {
                    let _ = ReleaseCapture();
                }
                if d >= 1000 {
                    let i = (d - 1000) as usize;
                    if s.hit(lo(lp), hi(lp)) == i as i32 {
                        s.activate(i);
                    }
                }
                if let Some(s) = a.settings.as_ref() {
                    s.redraw();
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_ESCAPE.0 {
                if a.popup.is_some() {
                    close_popup();
                } else {
                    let _ = DestroyWindow(h);
                }
                return LRESULT(0);
            }
            if let Some(s) = a.settings.as_mut() {
                let n = s.ctl.len() as i32;
                let vk = VIRTUAL_KEY(wp.0 as u16);
                if vk == VK_TAB {
                    let step = if GetKeyState(VK_SHIFT.0 as i32) < 0 { -1 } else { 1 };
                    let mut i = s.focus;
                    for _ in 0..n {
                        i = (i + step + n) % n;
                        if s.focusable(i as usize) {
                            s.focus = i;
                            break;
                        }
                    }
                } else if s.focus >= 0 {
                    let f = s.focus as usize;
                    let id = s.ctl[f].id;
                    match (s.ctl[f].k, vk) {
                        (K::Slider, VK_LEFT) | (K::Slider, VK_RIGHT) | (K::Slider, VK_PRIOR) | (K::Slider, VK_NEXT) => {
                            let (mn, mx) = range(id);
                            let step = if vk == VK_PRIOR || vk == VK_NEXT { ((mx - mn) / 10).max(1) } else { 1 };
                            let dir = if vk == VK_RIGHT || vk == VK_PRIOR { 1 } else { -1 };
                            set(id, (get(id) + dir * step).clamp(mn, mx));
                        }
                        (K::Check, VK_SPACE) | (K::Button, VK_SPACE) | (K::Button, VK_RETURN) | (K::Combo, VK_SPACE) | (K::Combo, VK_DOWN) => s.activate(f),
                        _ => {}
                    }
                }
                if let Some(s) = a.settings.as_ref() {
                    s.redraw();
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(h);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            a.settings = None;
            DefWindowProcW(h, m, wp, lp)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

struct Confirm {
    text: &'static str,
    hot: i32,
    result: i32,
    cw: i32,
    ch: i32,
    paper: Option<Img>,
}

static mut CONFIRM: Option<Confirm> = None;

#[allow(static_mut_refs)]
fn cf() -> &'static mut Confirm {
    unsafe { CONFIRM.as_mut().unwrap() }
}

fn confirm_buttons(k: f32) -> [RectF; 2] {
    [rf(70.0 * k, 82.0 * k, 110.0 * k, 30.0 * k), rf(200.0 * k, 82.0 * k, 110.0 * k, 30.0 * k)]
}

pub fn confirm(parent: HWND, title: &str, text: &'static str) -> bool {
    let k = k();
    unsafe {
        static REG: std::sync::Once = std::sync::Once::new();
        REG.call_once(|| register(w!("SOConfirm"), confirm_proc, 0));
        let (cw, ch) = ((380.0 * k) as i32, (130.0 * k) as i32);
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let mut r = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let _ = AdjustWindowRectEx(&mut r, style, false, WS_EX_DLGMODALFRAME);
        let (ww, wh) = (r.right - r.left, r.bottom - r.top);
        let mut pr = RECT::default();
        let _ = GetWindowRect(parent, &mut pr);
        let (x, y) = ((pr.left + pr.right - ww) / 2, (pr.top + pr.bottom - wh) / 2);
        CONFIRM = Some(Confirm { text, hot: -1, result: -1, cw, ch, paper: None });
        let t = wz(title);
        let hwnd = CreateWindowExW(WS_EX_DLGMODALFRAME, w!("SOConfirm"), PCWSTR(t.as_ptr()), style, x, y, ww, wh, Some(parent), None, Some(hinst()), None).unwrap();
        skin(hwnd, app().th);
        let _ = EnableWindow(parent, false);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while cf().result < 0 && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let yes = cf().result == 1;
        let _ = EnableWindow(parent, true);
        let _ = DestroyWindow(hwnd);
        let _ = SetForegroundWindow(parent);
        yes
    }
}

unsafe extern "system" fn confirm_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let (k, t) = (k(), app().th);
            let c = cf();
            let s = Surface::new(c.cw, c.ch, 4);
            bg_fill(&s, t, 41, &mut c.paper);
            let f = text_font(k);
            s.g.text_in(c.text, &f, rf(20.0 * k, 22.0 * k, 340.0 * k, 50.0 * k), &Brush::solid(t.title.argb(255)), None);
            for (i, r) in confirm_buttons(k).iter().enumerate() {
                let bgc = if c.hot == i as i32 { t.bg.mix(t.title, 0.24) } else { t.bg.mix(t.title, 0.14) };
                s.g.fill_rect(&Brush::solid(bgc.argb(255)), r.x, r.y, r.w, r.h);
                s.g.draw_path(&Pen::new(t.border.argb(255), 1.0), &Path::rect(rf(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0)));
                let label = if i == 0 { "Yes" } else { "No" };
                let tw = s.g.measure(label, &f, None);
                s.g.text(label, &f, r.x + (r.w - tw) / 2.0, r.y + (r.h - f.height(&s.g)) / 2.0, &Brush::solid(t.title.argb(255)), None);
            }
            s.blit(dc);
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE | WM_LBUTTONUP => {
            let c = cf();
            let (x, y) = (lo(lp) as f32, hi(lp) as f32);
            let hot = confirm_buttons(k()).iter().position(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h).map_or(-1, |i| i as i32);
            if m == WM_LBUTTONUP && hot >= 0 {
                c.result = if hot == 0 { 1 } else { 0 };
            } else if hot != c.hot {
                c.hot = hot;
                let _ = InvalidateRect(Some(h), None, false);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_ESCAPE.0 || wp.0 as u16 == VK_RETURN.0 {
                cf().result = 0;
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            cf().result = 0;
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

const HELP: &[(&str, bool)] = &[
    ("Help", true),
    ("Shows your Spotify song while World of Warcraft is open.", false),
    ("Previous, play/pause and next buttons control Spotify.", false),
    ("Shuffle and repeat buttons show Spotify's current setting.", false),
    ("A thin line shows how far the song is. Click it to jump there.", false),
    ("Drag the card to move it. Lock position stops dragging.", false),
    ("The volume bar sets Spotify's level in the Windows mixer.", false),
    ("Spectrum replaces the cover with 10 styles. Pick colour too.", false),
    ("Album colours (theme list) takes its colours from the cover.", false),
    ("The cover fades out as a song ends and the next one fades in.", false),
    ("Right-click the card or the tray icon for this menu.", false),
    ("Double-click the tray icon to open Settings. Esc closes it.", false),
    ("Settings are saved in TavernJukebox.ini beside the program.", false),
    ("", false),
    ("About", true),
    (concat!("Tavern Jukebox ", env!("CARGO_PKG_VERSION"), ", written in Rust."), false),
    ("Song, cover, progress and buttons use Windows media controls.", false),
    ("No Spotify login. The program does not use the network.", false),
    ("Spectrum listens only to Spotify's sound, while the card is", false),
    ("shown and playing. It is analysed in memory, never saved or sent.", false),
    ("Start with Windows adds one entry to your user startup list.", false),
    ("It is off until you tick it in this menu.", false),
];

struct HelpWin {
    hot: bool,
    done: bool,
    cw: i32,
    ch: i32,
    paper: Option<Img>,
}

static mut HELPWIN: Option<HelpWin> = None;

#[allow(static_mut_refs)]
fn hw() -> &'static mut HelpWin {
    unsafe { HELPWIN.as_mut().unwrap() }
}

fn help_button(k: f32, cw: i32, ch: i32) -> RectF {
    rf((cw as f32 - 110.0 * k) / 2.0, ch as f32 - 46.0 * k, 110.0 * k, 30.0 * k)
}

pub fn help_about() {
    if unsafe { (*std::ptr::addr_of!(HELPWIN)).is_some() } {
        return;
    }
    let k = k();
    let a = app();
    unsafe {
        static REG: std::sync::Once = std::sync::Once::new();
        REG.call_once(|| register(w!("SOHelp"), help_proc, 0));
        let (cw, ch) = ((500.0 * k) as i32, ((HELP.len() as f32 * 21.0 + 100.0) * k) as i32);
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let mut r = RECT { left: 0, top: 0, right: cw, bottom: ch };
        let _ = AdjustWindowRectEx(&mut r, style, false, WS_EX_DLGMODALFRAME);
        let (ww, wh) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = if a.game_w > 0 { (a.game_cx - ww / 2, a.game_cy - wh / 2) } else { (200, 200) };
        HELPWIN = Some(HelpWin { hot: false, done: false, cw, ch, paper: None });
        let hwnd = CreateWindowExW(WS_EX_DLGMODALFRAME, w!("SOHelp"), w!("Help & About"), style, x, y, ww, wh, None, None, Some(hinst()), None).unwrap();
        let ic = app_icon(16);
        SendMessageW(hwnd, WM_SETICON, Some(WPARAM(0)), Some(LPARAM(ic.0 as isize)));
        skin(hwnd, a.th);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut msg = MSG::default();
        while !hw().done && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = DestroyWindow(hwnd);
        HELPWIN = None;
    }
}

unsafe extern "system" fn help_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let (k, t) = (k(), app().th);
            let c = hw();
            let s = Surface::new(c.cw, c.ch, 4);
            bg_fill(&s, t, 43, &mut c.paper);
            let f = text_font(k);
            let ink = Brush::solid(t.title.argb(255));
            let dim = Brush::solid(t.sub.argb(255));
            let ico = app_icon(48);
            let mut y = 18.0 * k;
            for (line, head) in HELP.iter() {
                s.g.text(line, &f, 20.0 * k, y, if *head { &ink } else { &dim }, None);
                y += 21.0 * k;
            }
            let r = help_button(k, c.cw, c.ch);
            let bgc = if c.hot { t.bg.mix(t.title, 0.24) } else { t.bg.mix(t.title, 0.14) };
            s.g.fill_rect(&Brush::solid(bgc.argb(255)), r.x, r.y, r.w, r.h);
            s.g.draw_path(&Pen::new(t.border.argb(255), 1.0), &Path::rect(rf(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0)));
            let tw = s.g.measure("Close", &f, None);
            s.g.text("Close", &f, r.x + (r.w - tw) / 2.0, r.y + (r.h - f.height(&s.g)) / 2.0, &ink, None);
            s.blit(dc);
            let sz = (48.0 * k) as i32;
            let _ = DrawIconEx(dc, c.cw - sz - (20.0 * k) as i32, (14.0 * k) as i32, ico, sz, sz, 0, None, DI_NORMAL);
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE | WM_LBUTTONUP => {
            let c = hw();
            let r = help_button(k(), c.cw, c.ch);
            let (x, y) = (lo(lp) as f32, hi(lp) as f32);
            let hot = x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
            if m == WM_LBUTTONUP && hot {
                c.done = true;
            } else if hot != c.hot {
                c.hot = hot;
                let _ = InvalidateRect(Some(h), None, false);
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if wp.0 as u16 == VK_ESCAPE.0 || wp.0 as u16 == VK_RETURN.0 {
                hw().done = true;
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            hw().done = true;
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, lp),
    }
}

pub fn combo_pick(i: i32, idx: i32) {
    let id = match app().settings.as_ref() {
        Some(s) => s.ctl[i as usize].id,
        None => return,
    };
    set(id, idx);
    if let Some(s) = app().settings.as_ref() {
        s.redraw();
    }
}
