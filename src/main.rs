#![windows_subsystem = "windows"]
mod cfg;
mod gp;
mod media;
mod paper;
mod pix;
mod spec;
mod theme;
mod ui;

use cfg::Cfg;
use gp::*;
use std::sync::atomic::Ordering::*;
use std::time::Instant;
use theme::Theme;
use ui::{hi, hinst, lo, Img, Popup, Settings, Surface};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_NAME: PCWSTR = w!("TavernJukebox");
const WM_TRAY: u32 = 0x8002;
const WM_MOUSELEAVE: u32 = 0x02A3;

#[derive(Default)]
struct Scroller {
    texts: Vec<String>,
    fidx: Vec<usize>,
    cols: Vec<Col>,
    w: Vec<f32>,
    h: Vec<f32>,
    total: f32,
    bx: f32,
    pix: Vec<Img>,
    pp: i32,
}

impl Scroller {
    fn overflows(&self) -> bool {
        self.total > self.bx + 1.0
    }
    fn offset(&self, ms: i64, speed: f32) -> f32 {
        let over = self.total - self.bx;
        if over <= 1.0 {
            return 0.0;
        }
        let run = over / speed * 1000.0;
        let cycle = 2000.0 + run + 1500.0;
        let m = ms as f32 % cycle;
        if m < 2000.0 {
            0.0
        } else if m < 2000.0 + run {
            (m - 2000.0) / 1000.0 * speed
        } else {
            over
        }
    }
}

pub struct App {
    pub cfg: Cfg,
    pub th: &'static Theme,
    pub dpi: f32,
    pub hwnd: HWND,
    pub mg: Gfx,
    _mbmp: Bmp,
    _mpx: Box<[u32; 1]>,
    fmt: Fmt,
    fonts: Option<[Font; 3]>,
    sc: [Scroller; 2],
    btn: [(i32, i32, i32, i32); 5],
    modes: media::Modes,
    modes_fit: bool,
    prog_pos: i64,
    prog_dur: i64,
    prog_at: i64,
    prog_run: bool,
    art_prev: Option<Img>,
    art_prev_lv: f32,
    art_t0: i64,
    fade_timer: bool,
    anim: bool,
    last_frame: i64,
    s: f32,
    pad: f32,
    status_y: f32,
    status_h: f32,
    row_h: f32,
    art_size: f32,
    text_x: f32,
    show_ctl: bool,
    show_stat: bool,
    vol_drag: bool,
    vol: f32,
    vol_w: f32,
    vol_top: f32,
    vol_bottom: f32,
    vol_hold: i64,
    vol_rect: RectF,
    vol_horiz: bool,
    game_up: bool,
    base_dirty: bool,
    surf: Option<Surface>,
    sbuf: Option<Surface>,
    paper: Option<Img>,
    paper_kind: u8,
    paper_rad: f32,
    cover: Option<Img>,
    art: Option<Img>,
    next_trim: i64,
    w: i32,
    h: i32,
    state: i32,
    hover: i32,
    prog_hover: bool,
    title: String,
    artist: String,
    have_track: bool,
    is_shown: bool,
    dragging: bool,
    inside: bool,
    has_art: bool,
    ptop: f32,
    tb: (f32, f32),
    spec_want: bool,
    spec_live: bool,
    bars: [f32; spec::BARS],
    caps: [f32; spec::BARS],
    holds: [u8; spec::BARS],
    box1: RectF,
    box2: RectF,
    pos: (i32, i32),
    drag_cursor: (i32, i32),
    pub game_cx: i32,
    pub game_cy: i32,
    game_x: i32,
    game_y: i32,
    pub game_w: i32,
    game_h: i32,
    game_hwnd: HWND,
    owner_hwnd: HWND,
    scroll_t0: i64,
    tick_ms: u32,
    anim_on: bool,
    clock: Instant,
    pub settings: Option<Box<Settings>>,
    pub popup: Option<Box<Popup>>,
    pub layout_file: Option<String>,
    snap: Option<String>,
    taskbar_msg: u32,
    known: Vec<(u32, bool)>,
}

const FADE_MS: i64 = 600;
const END_MS: i64 = 2000;

static mut APP: *mut App = std::ptr::null_mut();

pub fn app() -> &'static mut App {
    unsafe { &mut *APP }
}

fn now_ms() -> i64 {
    app().clock.elapsed().as_millis() as i64
}

impl App {
    fn set_text(&mut self, st: i32, mut ti: String, mut ar: String) {
        self.state = st;
        self.have_track = st != 0;
        if !self.have_track {
            ti = "Nothing playing".into();
            ar = "Start Spotify and play a song".into();
            self.cover = None;
        }
        if ti != self.title || ar != self.artist {
            self.scroll_t0 = now_ms();
            if self.have_track {
                self.prog_dur = 0;
            }
        }
        self.title = ti;
        self.artist = ar;
        self.relayout();
        self.tick();
    }

    fn set_vol(&mut self, v: f32) {
        if self.vol_drag || now_ms() < self.vol_hold || (v - self.vol).abs() < 0.004 {
            return;
        }
        self.vol = v;
        self.present();
    }

    pub fn changed(&mut self) {
        self.relayout();
        self.cfg.save();
        if let Some(s) = self.settings.as_mut() {
            s.invalidate();
        }
    }

    pub fn reset_all(&mut self) {
        self.cfg.reset();
        self.cfg.save();
        self.relayout();
        self.tick();
        if let Some(s) = self.settings.as_ref() {
            unsafe {
                let _ = DestroyWindow(s.hwnd);
            }
        }
        self.settings = None;
        ui::open_settings(true);
    }

    pub fn reset_position(&mut self) {
        self.cfg.off_x = 0;
        self.cfg.off_y = -200;
        self.tick();
        self.cfg.save();
    }

    pub fn set_anchor(&mut self, a: &str) {
        let p = self.anchor_of(a, self.pos);
        self.cfg.anchor = a.into();
        self.cfg.off_x = p.0 - self.game_cx;
        self.cfg.off_y = p.1 - self.game_cy;
        self.cfg.save();
    }

    fn anchor_of(&self, a: &str, p: (i32, i32)) -> (i32, i32) {
        match a {
            "TOPLEFT" => p,
            "TOPRIGHT" => (p.0 + self.w, p.1),
            "BOTTOMLEFT" => (p.0, p.1 + self.h),
            "BOTTOMRIGHT" => (p.0 + self.w, p.1 + self.h),
            _ => (p.0 + self.w / 2, p.1 + self.h / 2),
        }
    }

    fn pos_for(&self, a: &str, ax: i32, ay: i32) -> (i32, i32) {
        match a {
            "TOPLEFT" => (ax, ay),
            "TOPRIGHT" => (ax - self.w, ay),
            "BOTTOMLEFT" => (ax, ay - self.h),
            "BOTTOMRIGHT" => (ax - self.w, ay - self.h),
            _ => (ax - self.w / 2, ay - self.h / 2),
        }
    }

    fn placed(&self) -> (i32, i32) {
        let mut p = self.pos_for(&self.cfg.anchor, self.game_cx + self.cfg.off_x, self.game_cy + self.cfg.off_y);
        p.0 = self.game_x.max(p.0.min(self.game_x + self.game_w - self.w));
        p.1 = self.game_y.max(p.1.min(self.game_y + self.game_h - self.h));
        p
    }

    fn vol_on(&self) -> bool {
        self.cfg.vol_on()
    }

    fn relayout(&mut self) {
        if self.cfg.theme == "Album colours" {
            theme::album_from(self.cover.as_ref().map(|c| &c.px[..]));
        }
        self.th = theme::get(&self.cfg.theme);
        let th = self.th;
        let c = &self.cfg;
        let s = (c.scale * self.dpi as f64 / 96.0) as f32;
        self.s = s;
        let retro = th.tex == 8;
        let fam = if retro { "Consolas" } else { "Segoe UI" };
        let ft = Font::new(fam, (c.font as f32 * s).max(6.0), 1);
        let fa = Font::new(fam, (c.font as f32 * 0.85 * s).max(6.0), 0);
        let fs = Font::new(fam, (c.status as f32 * s * if retro { 1.2 } else { 1.0 }).max(6.0), retro as i32);
        let (ht, ha) = (ft.height(&self.mg), fa.height(&self.mg));
        self.status_h = fs.height(&self.mg);
        let sh = self.status_h;
        self.pad = (8.0 + self.th.frame) * s;
        let pad = self.pad;
        let tbh = if retro && !c.minimal { (9.0 * s).round() } else { 0.0 };
        self.tb = (((th.frame + 1.5) * s).round(), tbh);
        self.ptop = if tbh > 0.0 { self.tb.0 + tbh + 3.0 * s } else { pad };
        self.w = (c.width as f32 * s).round_ties_even() as i32;
        let wf = self.w as f32;
        let bs = 18.0 * s * c.buttons as f32 / 100.0;
        self.show_stat = !c.minimal || c.min_status;
        self.show_ctl = !c.minimal || c.min_controls;
        self.row_h = if self.show_stat && self.show_ctl {
            sh.max(bs)
        } else if self.show_ctl {
            bs
        } else if self.show_stat {
            sh
        } else {
            0.0
        };
        if c.minimal && c.min_volume {
            self.row_h = self.row_h.max(sh);
        }
        let row_h = self.row_h;
        self.has_art = c.art && !c.minimal;
        self.vol_w = if c.vol_strip() { (18.0 + 2.0 * self.th.frame) * s } else { 0.0 };
        let x0 = if c.vol_strip() && c.vol_left { self.vol_w } else { 0.0 };
        let xr = wf - if c.vol_strip() && !c.vol_left { self.vol_w } else { 0.0 };
        let (t1, t2, f1);
        let mut tr = xr - pad;
        if c.minimal {
            self.h = (pad + ht + if row_h > 0.0 { 4.0 * s + row_h } else { 0.0 } + pad).ceil() as i32;
            self.text_x = x0 + pad + 4.0 * s;
            let bw = xr - pad - 4.0 * s - self.text_x;
            self.box1 = rf(self.text_x, pad, bw, ht);
            self.status_y = pad + ht + 4.0 * s;
            self.art_size = 0.0;
            t1 = (vec![self.title.clone(), if retro { format!("  -  {}", self.artist) } else { format!("  \u{B7}  {}", self.artist) }], vec![0usize, 1], vec![th.title, th.sub], bw);
            t2 = (vec![], vec![], vec![], 1.0);
        } else {
            self.h = (self.ptop + ht + 2.0 * s + ha + 6.0 * s + row_h + pad).ceil() as i32;
            self.art_size = self.h as f32 - self.ptop - pad;
            let art_right = self.has_art && c.art_right;
            self.text_x = x0 + pad + if self.has_art && !art_right { self.art_size + 10.0 * s } else { 4.0 * s };
            if art_right {
                tr = xr - pad - self.art_size - 10.0 * s;
            }
            let bw = tr - self.text_x;
            self.box1 = rf(self.text_x, self.ptop, bw, ht);
            self.box2 = rf(self.text_x, self.ptop + ht + 2.0 * s, bw, ha);
            self.status_y = self.h as f32 - pad - row_h;
            t1 = (vec![self.title.clone()], vec![0usize], vec![th.title], bw);
            t2 = (vec![self.artist.clone()], vec![1usize], vec![th.sub], bw);
        }
        f1 = [&ft, &fa, &fs];
        for (i, t) in [t1, t2].into_iter().enumerate() {
            let sc = &mut self.sc[i];
            sc.w.clear();
            sc.h.clear();
            sc.total = 0.0;
            for (j, text) in t.0.iter().enumerate() {
                let wd = self.mg.measure(text, f1[t.1[j]], Some(&self.fmt));
                sc.w.push(wd);
                sc.h.push(f1[t.1[j]].height(&self.mg));
                sc.total += wd;
            }
            sc.texts = t.0;
            sc.fidx = t.1;
            sc.cols = t.2;
            sc.bx = t.3;
        }
        if retro {
            for i in 0..2 {
                let sc = &mut self.sc[i];
                sc.pix.clear();
                if sc.texts.is_empty() {
                    continue;
                }
                let base = if i == 0 || c.minimal { ht } else { ha };
                let p = ((base * 0.8 / 7.0).floor() as i32).max(1);
                let imgs: Vec<_> = sc.texts.iter().zip(&sc.cols).map(|(t, cl)| pix::render(t, p, cl.argb(255))).collect();
                if imgs.iter().all(|x| x.is_some()) {
                    sc.total = 0.0;
                    for (j, im) in imgs.into_iter().enumerate() {
                        let (px, w, h) = im.unwrap();
                        sc.w[j] = w as f32;
                        sc.h[j] = h as f32;
                        sc.total += w as f32;
                        sc.pix.push(Img::new(px, w, h));
                    }
                    sc.pp = p;
                }
            }
        } else {
            self.sc[0].pix.clear();
            self.sc[1].pix.clear();
        }
        let hf = self.h as f32;
        self.vol_rect = rf(if c.vol_left { 0.0 } else { wf - self.vol_w }, 0.0, self.vol_w, hf);
        self.vol_top = self.ptop;
        self.vol_bottom = hf - pad;
        let by = (self.status_y + row_h / 2.0 - bs / 2.0) as i32;
        for i in 0..3 {
            self.btn[i] = ((tr - (3 - i) as f32 * bs) as i32, by, bs as i32, bs as i32);
        }
        let mg = bs * 0.6;
        self.btn[3] = ((tr - 3.0 * bs - mg - 2.0 * bs) as i32, by, bs as i32, bs as i32);
        self.btn[4] = ((tr - 3.0 * bs - mg - bs) as i32, by, bs as i32, bs as i32);
        let first = if self.modes.can_shuffle { self.btn[3].0 } else { self.btn[4].0 } as f32;
        self.modes_fit = c.modes_btn && self.show_ctl && self.have_track && (self.modes.can_shuffle || self.modes.can_repeat) && first >= self.text_x + sh * 0.7 + 16.0 * s;
        self.vol_horiz = c.minimal && c.min_volume;
        if self.vol_horiz {
            let from = self.text_x + if self.show_stat { sh * 0.7 + 6.0 * s + self.mg.measure("Playing", &fs, None) + 12.0 * s } else { 0.0 };
            let to = if self.show_ctl { self.ctl_left() - 8.0 * s } else { self.text_x + self.box1.w };
            self.vol_rect = rf(from, self.status_y, to - from, row_h);
            self.vol_horiz = to - from >= 50.0 * s;
        }
        self.art = None;
        if self.has_art {
            if let Some(cv) = self.cover.as_ref() {
                let a = self.art_size.ceil() as i32;
                let img = Img::new(vec![0u32; (a * a) as usize], a, a);
                let g = img.bmp.gfx();
                g.bicubic();
                g.clip_path(&Path::round(rf(0.0, 0.0, a as f32, a as f32), if self.cfg.rounded { 6.0 * self.s } else { 0.0 }));
                g.image(&cv.bmp, 0.0, 0.0, a as f32, a as f32);
                drop(g);
                self.art = Some(img);
            }
        }
        self.fonts = Some([ft, fa, fs]);
        if self.surf.as_ref().map_or(true, |b| b.w != self.w || b.h != self.h) {
            self.surf = Some(Surface::new(self.w, self.h, 4));
            self.sbuf = Some(Surface::new(self.w, self.h, 4));
        }
        if self.th.tex != 0 {
            let rad = if c.rounded { 10.0 * s } else { 0.0 };
            if self.paper_kind != self.th.tex || self.paper_rad != rad || self.paper.as_ref().map_or(true, |p| p.px.len() != (self.w * self.h) as usize) {
                self.paper = Some(Img::new(paper::make(self.th.tex, self.w, self.h, 11, s, rad), self.w, self.h));
                self.paper_kind = self.th.tex;
                self.paper_rad = rad;
            }
        } else {
            self.paper = None;
        }
        media::VOL_ON.store(self.vol_on(), Relaxed);
        if !media::PROG_ON.swap(true, Relaxed) {
            media::CHANGED.set();
        }
        self.prog_sync();
        if let Some(f) = &self.layout_file {
            let r = self.vol_rect;
            let t = format!("size {} {}\nbtn0 {} {} {} {}\nbtn1 {} {} {} {}\nbtn2 {} {} {} {}\nbtn3 {} {} {} {}\nbtn4 {} {} {} {}\nvol {} {} {} {} {} {}\nprog {} {} {} {}\n", self.w, self.h, self.btn[0].0, self.btn[0].1, self.btn[0].2, self.btn[0].3, self.btn[1].0, self.btn[1].1, self.btn[1].2, self.btn[1].3, self.btn[2].0, self.btn[2].1, self.btn[2].2, self.btn[2].3, self.btn[3].0, self.btn[3].1, self.btn[3].2, self.btn[3].3, self.btn[4].0, self.btn[4].1, self.btn[4].2, self.btn[4].3, r.x as i32, r.y as i32, r.w as i32, r.h as i32, self.vol_top as i32, self.vol_bottom as i32, self.prog_geom().0 as i32, self.prog_geom().1 as i32, self.prog_geom().2 as i32, self.prog_geom().3 as i32);
            let _ = std::fs::write(format!("{}.card", f), t);
        }
        if self.is_shown && !self.dragging {
            self.pos = self.placed();
        }
        self.update_anim();
        self.spec_live = self.spec_show();
        self.spec_sync();
        self.present();
    }

    fn btn_vis(&self, i: usize) -> bool {
        match i {
            3 => self.modes_fit && self.modes.can_shuffle,
            4 => self.modes_fit && self.modes.can_repeat,
            _ => true,
        }
    }

    fn ctl_left(&self) -> f32 {
        for i in [3, 4] {
            if self.btn_vis(i) {
                return self.btn[i].0 as f32;
            }
        }
        self.btn[0].0 as f32
    }

    fn prog_frac(&self) -> Option<f32> {
        if !self.cfg.progress || !self.have_track || self.prog_dur <= 0 {
            return None;
        }
        let pos = self.prog_pos + if self.state == 2 { now_ms() - self.prog_at } else { 0 };
        Some((pos as f32 / self.prog_dur as f32).clamp(0.0, 1.0))
    }

    fn prog_sync(&mut self) {
        let want = self.is_shown && self.prog_frac().is_some() && self.state == 2;
        if want != self.prog_run {
            self.prog_run = want;
            unsafe {
                if want {
                    SetTimer(Some(self.hwnd), 4, 1000, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), 4);
                }
            }
        }
    }

    fn chip_w(&self) -> f32 {
        let s = self.s;
        let ic = self.status_h * 0.7;
        let (lw, _) = self.status_pix();
        ic + 10.0 * s + if lw > 0.0 { 6.0 * s + lw } else { 0.0 }
    }

    fn prog_geom(&self) -> (f32, f32, f32, f32) {
        let (s, c) = (self.s, &self.cfg);
        let retro = self.th.tex == 8;
        let x0 = (if c.vol_strip() && c.vol_left { self.vol_w } else { 0.0 }) + self.pad;
        let x1 = self.w as f32 - (if c.vol_strip() && !c.vol_left { self.vol_w } else { 0.0 }) - self.pad;
        let base = if retro { 3.0 * s } else { (2.5 * s).max(2.0) };
        let lt = if self.prog_hover { base * 1.8 } else { base };
        let y = self.h as f32 - self.pad + if retro { 1.5 * s } else { 2.0 * s } - (lt - base) / 2.0;
        (x0, y, x1 - x0, lt)
    }

    fn prog_hit(&self, p: (i32, i32)) -> Option<f32> {
        self.prog_frac()?;
        let (x0, y, w, lt) = self.prog_geom();
        let (px, py) = (p.0 as f32, p.1 as f32);
        let m = 6.0 * self.s;
        if px >= x0 && px <= x0 + w && py >= y + lt / 2.0 - m && py <= y + lt / 2.0 + m {
            Some(((px - x0) / w).clamp(0.0, 1.0))
        } else {
            None
        }
    }

    fn draw_progress(&self, g: &Gfx) {
        let f = match self.prog_frac() {
            Some(f) => f,
            None => return,
        };
        let (th, s, c) = (self.th, self.s, &self.cfg);
        let retro = th.tex == 8;
        let (x0, y, w, lt) = self.prog_geom();
        if retro {
            let m = s.max(1.0);
            g.fill_rect(&Brush::solid(Col(0, 0, 0).argb(255)), x0 - m, y - m, w + 2.0 * m, lt + 2.0 * m);
            let (seg, gap) = (3.0 * s, 1.0 * s);
            let n = ((w + gap) / (seg + gap)) as i32;
            let lit = (f * n as f32).round() as i32;
            for k in 0..lit {
                let t = k as f32 / (n - 1).max(1) as f32;
                g.fill_rect(&Brush::solid(self.spec_ramp(t).argb(255)), x0 + k as f32 * (seg + gap), y, seg, lt);
            }
        } else {
            let p = Path::round(rf(x0, y, w, lt), lt / 2.0);
            g.fill_path(&Brush::solid(th.sub.argb(55)), &p);
            if f > 0.0 {
                g.fill_path(&Brush::solid(th.accent.argb(255)), &Path::round(rf(x0, y, (w * f).max(lt), lt), lt / 2.0));
            }
        }
        if retro && c.progress && self.show_stat && !c.minimal {
            let el = ((f * self.prog_dur as f32) / 1000.0) as i64;
            let txt = format!("{:02}:{:02}", el / 60, el % 60);
            let p = self.status_pix().1;
            let left = self.text_x - 4.0 * s + self.chip_w() + 8.0 * s;
            let tw = (5 * 6 - 1) as f32 * p as f32;
            let right = self.ctl_left() - 6.0 * s;
            if self.show_ctl && left + tw + 10.0 * s <= right {
                let (m, ry) = (1.5 * s, self.status_y + (self.row_h - self.status_h) / 2.0);
                self.lcd(g, left, ry - m, tw + 10.0 * s, self.status_h + 2.0 * m);
                if let Some((px, w, h)) = pix::render(&txt, p, Col(58, 192, 58).argb(255)) {
                    let im = Img::new(px, w, h);
                    g.image(&im.bmp, (left + 5.0 * s).round(), (self.status_y + self.row_h / 2.0 - 3.5 * p as f32).round(), w as f32, h as f32);
                }
            }
        }
    }

    fn update_anim(&mut self) {
        let need = self.is_shown && (self.sc[0].overflows() || self.sc[1].overflows());
        if need != self.anim_on {
            self.anim_on = need;
            unsafe {
                if need {
                    SetTimer(Some(self.hwnd), 2, 33, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), 2);
                }
            }
        }
    }

    fn draw_strip(&self, g: &Gfx, i: usize, bx: RectF) {
        let sc = &self.sc[i];
        let fonts = self.fonts.as_ref().unwrap();
        let mut x = bx.x - sc.offset(now_ms() - self.scroll_t0, 45.0 * self.s);
        g.clip_rect(bx);
        if !sc.pix.is_empty() {
            let y = (bx.y + bx.h / 2.0 - 3.5 * sc.pp as f32).round();
            for j in 0..sc.pix.len() {
                g.image(&sc.pix[j].bmp, x.round(), y, sc.w[j], sc.h[j]);
                x += sc.w[j];
            }
            g.reset_clip();
            return;
        }
        for j in 0..sc.texts.len() {
            let b = Brush::solid(sc.cols[j].argb(255));
            g.text(&sc.texts[j], &fonts[sc.fidx[j]], x, bx.y + (bx.h - sc.h[j]) / 2.0, &b, Some(&self.fmt));
            x += sc.w[j];
        }
        g.reset_clip();
    }

    fn draw_static(&self, g: &Gfx) {
        let (th, s, c) = (self.th, self.s, &self.cfg);
        let (wf, hf) = (self.w as f32, self.h as f32);
        g.quality(if th.tex == 8 { 1 } else { 4 });
        g.clear(0);
        let r = if c.rounded { 10.0 * s } else { 0.0 };
        let p = Path::round(rf(0.5, 0.5, wf - 1.0, hf - 1.0), r);
        let b = match (&self.paper, th.tex != 0) {
            (Some(pp), true) => Brush::texture(&pp.bmp),
            _ => Brush::solid(th.bg.argb(255)),
        };
        g.fill_path(&b, &p);
        if th.frame == 0.0 {
            g.draw_path(&Pen::new(th.border.argb(255), s.max(1.0)), &p);
        }
        if th.tex == 8 {
            let (b1, b2, m) = (self.box1, self.box2, 1.5 * s);
            let bottom = if c.minimal { b1.y + b1.h } else { b2.y + b2.h };
            self.lcd(g, b1.x - 4.0 * s, b1.y - m, b1.w + 8.0 * s, bottom - b1.y + 2.0 * m);
            if self.show_stat {
                let wd = self.chip_w();
                self.lcd(g, self.text_x - 4.0 * s, self.status_y + (self.row_h - self.status_h) / 2.0 - m, wd, self.status_h + 2.0 * m);
            }
            if self.tb.1 > 0.0 {
                self.title_bar(g);
            }
        }
        if self.has_art {
            let ar = self.art_rect();
            let p = Path::round(ar, if c.rounded { 6.0 * s } else { 0.0 });
            if self.spec_live {
                g.fill_path(&Brush::solid(th.bg.mix(Col(0, 0, 0), if th.tex == 8 { 1.0 } else { 0.78 }).argb(255)), &p);
                g.draw_path(&Pen::new(th.sub.argb(90), s.max(1.0)), &p);
                if th.tex == 8 && self.spec_classic() && c.spec_style == "Bars" {
                    let (ix, iy, ih, bw, gap, segs, step) = self.spec_geom();
                    let dot = Brush::solid(Col(24, 33, 41).argb(255));
                    for i in 0..spec::BARS {
                        for k in 0..segs {
                            g.fill_rect(&dot, ix + i as f32 * (bw + gap), iy + ih - (k + 1) as f32 * step + step * 0.12, bw, step * 0.76);
                        }
                    }
                }
            } else if self.art.is_none() {
                g.fill_path(&Brush::solid(th.sub.argb(60)), &p);
            }
        }
        if self.vol_on() {
            self.draw_volume(g);
        }
        let fs = &self.fonts.as_ref().unwrap()[2];
        let ic = self.status_h * 0.7;
        let iy = self.status_y + (self.row_h - ic) / 2.0;
        if self.show_stat {
            let b = Brush::solid(if self.state == 2 { th.accent } else { th.sub }.argb(255));
            let lab = if self.state == 2 && th.tex == 8 { th.accent } else { th.sub };
            let tx = self.text_x;
            if self.state == 2 {
                g.fill_poly(&b, &[pf(tx, iy), pf(tx, iy + ic), pf(tx + ic, iy + ic / 2.0)]);
            } else if self.state == 1 {
                g.fill_rect(&b, tx, iy, ic * 0.35, ic);
                g.fill_rect(&b, tx + ic * 0.65, iy, ic * 0.35, ic);
            }
            let label = if self.state == 2 { "Playing" } else if self.state == 1 { "Paused" } else { "Idle" };
            if th.tex == 8 {
                let (lw, p) = self.status_pix();
                if lw > 0.0 {
                    if let Some((px, w, h)) = pix::render(label, p, lab.argb(255)) {
                        let im = Img::new(px, w, h);
                        g.image(&im.bmp, (tx + ic + 6.0 * s).round(), (self.status_y + self.row_h / 2.0 - 3.5 * p as f32).round(), w as f32, h as f32);
                    }
                }
            } else {
                g.text(label, fs, tx + ic + 6.0 * s, self.status_y + (self.row_h - self.status_h) / 2.0, &Brush::solid(lab.argb(255)), Some(&self.fmt));
            }
        }
        if self.show_ctl && self.have_track && (c.controls == "Always" || (c.controls == "Mouseover" && self.inside)) {
            for i in 0..5 {
                if self.btn_vis(i) {
                    self.draw_button(g, i);
                }
            }
        }
    }

    fn art_rect(&self) -> RectF {
        let c = &self.cfg;
        let ax = if c.art_right {
            self.w as f32 - if c.vol_strip() && !c.vol_left { self.vol_w } else { 0.0 } - self.pad - self.art_size
        } else {
            (if c.vol_strip() && c.vol_left { self.vol_w } else { 0.0 }) + self.pad
        };
        rf(ax, self.ptop, self.art_size, self.art_size)
    }

    fn spec_show(&self) -> bool {
        self.cfg.spectrum && self.has_art && (spec::STATE.load(Relaxed) == 1)
    }

    fn spec_sync(&mut self) {
        let want = self.cfg.spectrum && self.has_art && self.is_shown && self.state == 2;
        if want != self.spec_want {
            self.spec_want = want;
            spec::set_wanted(want);
        }
        if want != self.anim {
            self.anim = want;
            unsafe {
                if want {
                    SetTimer(Some(self.hwnd), 3, 40, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), 3);
                }
            }
            if !want {
                self.bars = [0.0; spec::BARS];
                self.caps = [0.0; spec::BARS];
                if self.spec_live {
                    self.present();
                }
            }
        }
        let live = self.spec_show();
        if live != self.spec_live {
            self.spec_live = live;
            self.present();
        }
    }

    fn spec_frame(&mut self) {
        let live = self.spec_show();
        if live != self.spec_live {
            self.spec_live = live;
            self.present();
            return;
        }
        if !live {
            return;
        }
        let now = now_ms();
        let dt = (now - self.last_frame).clamp(1, 100) as f32;
        self.last_frame = now;
        let k = dt / 40.0;
        let awake = self.state == 2;
        for i in 0..spec::BARS {
            let v = if awake { spec::LEVELS[i].load(Relaxed) as f32 / 255.0 } else { 0.0 };
            self.bars[i] = v.max(self.bars[i] - 0.09 * k);
            if self.bars[i] >= self.caps[i] {
                self.caps[i] = self.bars[i];
                self.holds[i] = 8;
            } else if self.holds[i] > 0 {
                self.holds[i] = self.holds[i].saturating_sub(k.round().max(1.0) as u8);
            } else {
                self.caps[i] = (self.caps[i] - 0.025 * k).max(self.bars[i]);
            }
        }
        self.render();
    }

    fn status_pix(&self) -> (f32, i32) {
        let s = self.s;
        let label = if self.state == 2 { "Playing" } else if self.state == 1 { "Paused" } else { "Idle" };
        let n = label.len() as i32;
        let end = if self.show_ctl { self.ctl_left() - 4.0 * s } else { self.box1.x + self.box1.w + 4.0 * s };
        let avail = end - (self.text_x - 4.0 * s) - self.status_h * 0.7 - 16.0 * s;
        let mut p = ((self.status_h * 0.8 / 7.0).floor() as i32).max(1);
        while p > 1 && ((n * 6 - 1) * p) as f32 > avail {
            p -= 1;
        }
        let w = ((n * 6 - 1) * p) as f32;
        (if w > avail { 0.0 } else { w }, p)
    }

    fn title_bar(&self, g: &Gfx) {
        let s = self.s;
        let (y, h) = self.tb;
        let (x0, x1) = (7.0 * s, self.w as f32 - 7.0 * s);
        let rows = (h / s.round().max(1.0)).floor() as i32;
        let rh = h / rows as f32;
        for r in 0..rows {
            let col = if r % 2 == 0 { Col(74, 84, 122) } else { Col(36, 42, 70) };
            g.fill_rect(&Brush::solid(col.argb(255)), x0, y + r as f32 * rh, x1 - x0, rh);
        }
        let name = self.cfg.theme.to_uppercase();
        let p = ((h * 0.74 / 7.0).floor() as i32).max(1);
        if let Some((px, w, ph)) = pix::render(&name, p, Col(206, 214, 232).argb(255)) {
            let pw = w as f32 + 10.0 * s;
            let cx = self.w as f32 / 2.0;
            g.fill_rect(&Brush::solid(Col(22, 26, 44).argb(255)), (cx - pw / 2.0).round(), y, pw.round(), h);
            let im = Img::new(px, w, ph);
            g.image(&im.bmp, (cx - w as f32 / 2.0).round(), (y + h / 2.0 - 3.5 * p as f32).round(), w as f32, ph as f32);
        }
    }

    fn lcd(&self, g: &Gfx, x: f32, y: f32, w: f32, h: f32) {
        let m = self.s.max(1.0);
        g.fill_rect(&Brush::solid(Col(112, 120, 142).argb(255)), x, y, w, h);
        g.fill_rect(&Brush::solid(Col(6, 8, 14).argb(255)), x, y, w - m, h - m);
        g.fill_rect(&Brush::solid(Col(0, 0, 0).argb(255)), x + m, y + m, w - 2.0 * m, h - 2.0 * m);
    }

    fn spec_classic(&self) -> bool {
        let n = self.cfg.spec_color.as_str();
        n == "Classic" || (n == "Match theme" && self.th.tex == 8)
    }

    fn spec_ramp(&self, t: f32) -> Col {
        const RAMP: [(u8, u8, u8); 16] = [(24, 132, 8), (41, 148, 0), (49, 156, 8), (57, 181, 16), (50, 190, 16), (41, 206, 16), (148, 222, 33), (189, 222, 41), (214, 181, 33), (222, 165, 24), (198, 123, 8), (214, 115, 0), (214, 102, 0), (214, 90, 0), (206, 41, 16), (239, 49, 16)];
        let r = RAMP[((t.clamp(0.0, 1.0) * 15.999) as usize).min(15)];
        Col(r.0, r.1, r.2)
    }

    fn spec_col(&self, t: f32, cap: bool) -> Col {
        let name = self.cfg.spec_color.as_str();
        let th = self.th;
        if self.spec_classic() {
            if cap {
                return Col(150, 150, 150);
            }
            return self.spec_ramp(t);
        }
        let lift = |c: Col| {
            let lum = c.0 as f32 * 0.3 + c.1 as f32 * 0.59 + c.2 as f32 * 0.11;
            let f = if lum < 120.0 { 120.0 / lum.max(8.0) } else { 1.0 };
            Col((c.0 as f32 * f).min(255.0) as u8, (c.1 as f32 * f).min(255.0) as u8, (c.2 as f32 * f).min(255.0) as u8)
        };
        let (lo, hi) = match name {
            "Green" => (Col(36, 170, 70), Col(150, 255, 170)),
            "Blue" => (Col(50, 110, 230), Col(160, 205, 255)),
            "Purple" => (Col(130, 76, 220), Col(214, 180, 255)),
            "Red" => (Col(200, 40, 36), Col(255, 150, 130)),
            "Gold" => (Col(214, 160, 40), Col(255, 228, 140)),
            "White" => (Col(176, 180, 190), Col(255, 255, 255)),
            _ => (lift(th.accent), lift(th.title)),
        };
        if cap {
            hi
        } else {
            lo.mix(hi, t * t * 0.8)
        }
    }

    fn spec_geom(&self) -> (f32, f32, f32, f32, f32, i32, f32) {
        let s = self.s;
        let ar = self.art_rect();
        let (ix, iy, iw, ih) = (ar.x + 5.0 * s, ar.y + 5.0 * s, ar.w - 10.0 * s, ar.h - 10.0 * s);
        let n = spec::BARS as f32;
        let gap = (iw / n * 0.22).max(1.0);
        let bw = (iw - gap * (n - 1.0)) / n;
        let seg = (ih / 12.0).max(2.0);
        let segs = (ih / seg).floor() as i32;
        (ix, iy, ih, bw, gap, segs, ih / segs as f32)
    }

    fn spec_box(&self) -> (f32, f32, f32, f32) {
        let s = self.s;
        let ar = self.art_rect();
        (ar.x + 5.0 * s, ar.y + 5.0 * s, ar.w - 10.0 * s, ar.h - 10.0 * s)
    }

    fn spec_curve(&self, ix: f32, iy: f32, iw: f32, ih: f32) -> Vec<PointF> {
        let n = spec::BARS;
        let mut c = vec![pf(ix, iy + ih - self.bars[0] * ih * 0.96)];
        for i in 0..n {
            c.push(pf(ix + iw * (i as f32 + 0.5) / n as f32, iy + ih - self.bars[i] * ih * 0.96));
        }
        c.push(pf(ix + iw, iy + ih - self.bars[n - 1] * ih * 0.96));
        let mut out = Vec::new();
        for i in 0..c.len() - 1 {
            let (p0, p1, p2, p3) = (c[i.saturating_sub(1)], c[i], c[i + 1], c[(i + 2).min(c.len() - 1)]);
            for k in 0..6 {
                let t = k as f32 / 6.0;
                let (t2, t3) = (t * t, t * t * t);
                let f = |a: f32, b: f32, c2: f32, d: f32| 0.5 * ((2.0 * b) + (-a + c2) * t + (2.0 * a - 5.0 * b + 4.0 * c2 - d) * t2 + (-a + 3.0 * b - 3.0 * c2 + d) * t3);
                out.push(pf(f(p0.x, p1.x, p2.x, p3.x), f(p0.y, p1.y, p2.y, p3.y).clamp(iy, iy + ih)));
            }
        }
        out.push(c[c.len() - 1]);
        out
    }

    fn draw_spec(&self, g: &Gfx) {
        let s = self.s;
        let (ix, iy, iw, ih) = self.spec_box();
        let n = spec::BARS;
        let style = self.cfg.spec_style.as_str();
        let br = |c: Col| Brush::solid(c.argb(255));
        let slices = |x: f32, w: f32, bottom: f32, top: f32, up: bool, sl: i32, full: f32| {
            let sh = full / sl as f32;
            for j in 0..sl {
                let (a, b) = if up { (bottom - (j + 1) as f32 * sh, bottom - j as f32 * sh) } else { (bottom + j as f32 * sh, bottom + (j + 1) as f32 * sh) };
                let (y0, y1) = if up { (a.max(top), b) } else { (a, b.min(top)) };
                if y1 - y0 <= 0.0 {
                    break;
                }
                g.fill_rect(&br(self.spec_col((j as f32 + 0.5) / sl as f32, false)), x, y0, w, y1 - y0 + 0.5);
            }
        };
        let (wide, narrow) = (iw / n as f32 * 0.22, iw / n as f32 * 0.4);
        match style {
            "Solid bars" | "Blocks" | "Dots" | "Thin lines" | "Mirrored" => {
                let gap = if style == "Blocks" { narrow } else { wide.max(1.0) };
                let bw = (iw - gap * (n as f32 - 1.0)) / n as f32;
                for i in 0..n {
                    let x = ix + i as f32 * (bw + gap);
                    let (lv, cp) = (self.bars[i], self.caps[i]);
                    match style {
                        "Solid bars" => {
                            slices(x, bw, iy + ih, iy + ih - lv * ih, true, 16, ih);
                            if cp > 0.02 {
                                g.fill_rect(&br(self.spec_col(1.0, true)), x, iy + ih - cp * ih - 2.0 * s, bw, 2.0 * s);
                            }
                        }
                        "Blocks" => {
                            let (segs, step) = (6, ih / 6.0);
                            let lit = (lv * segs as f32).round() as i32;
                            for k in 0..lit {
                                g.fill_rect(&br(self.spec_col((k as f32 + 0.5) / segs as f32, false)), x, iy + ih - (k + 1) as f32 * step + step * 0.1, bw, step * 0.8);
                            }
                        }
                        "Dots" => {
                            let (segs, step) = (12, ih / 12.0);
                            let d = bw.min(step) * 0.8;
                            let lit = (lv * segs as f32).round() as i32;
                            let capk = ((cp * segs as f32).round() as i32).min(segs);
                            for k in 0..segs {
                                let is_cap = k + 1 == capk && capk > lit;
                                if k < lit || is_cap {
                                    let col = self.spec_col(k as f32 / (segs - 1) as f32, is_cap);
                                    g.fill_ellipse(&br(col), x + (bw - d) / 2.0, iy + ih - (k + 1) as f32 * step + (step - d) / 2.0, d, d);
                                }
                            }
                        }
                        "Thin lines" => {
                            let lw = (bw * 0.22).max(1.5 * s);
                            let top = iy + ih - lv * ih;
                            g.fill_rect(&br(self.spec_col(lv * 0.7, false)), x + (bw - lw) / 2.0, top, lw, iy + ih - top);
                            let d = bw * 0.7;
                            g.fill_ellipse(&br(self.spec_col(lv, false)), x + (bw - d) / 2.0, top - d / 2.0, d, d);
                        }
                        _ => {
                            let (cy, half) = (iy + ih / 2.0, ih / 2.0);
                            slices(x, bw, cy, cy - lv * half, true, 10, half);
                            slices(x, bw, cy, cy + lv * half, false, 10, half);
                        }
                    }
                }
            }
            "Filled curve" | "Line curve" => {
                let pts = self.spec_curve(ix, iy, iw, ih);
                if style == "Filled curve" {
                    let mut poly = pts.clone();
                    poly.push(pf(ix + iw, iy + ih));
                    poly.push(pf(ix, iy + ih));
                    g.clip_path(&Path::poly(&poly));
                    slices(ix, iw, iy + ih, iy, true, 20, ih);
                    g.reset_clip();
                    g.lines(&Pen::new(self.spec_col(1.0, true).argb(255), 1.5 * s).round(), &pts);
                } else {
                    let col = self.spec_col(0.6, false);
                    let mut poly = pts.clone();
                    poly.push(pf(ix + iw, iy + ih));
                    poly.push(pf(ix, iy + ih));
                    g.fill_poly(&Brush::solid(col.argb(36)), &poly);
                    g.lines(&Pen::new(col.argb(70), 6.0 * s).round(), &pts);
                    g.lines(&Pen::new(self.spec_col(0.8, false).argb(255), 2.0 * s).round(), &pts);
                }
            }
            "Oscilloscope" => {
                let (cy, amp) = (iy + ih / 2.0, ih * 0.45);
                g.fill_rect(&Brush::solid(self.th.sub.argb(50)), ix, cy - 0.5 * s, iw, s.max(1.0));
                let v = |k: usize| (spec::WAVE[k].load(Relaxed) as f32 - 128.0) / 127.0;
                for k in 0..63 {
                    let (a, b) = (v(k), v(k + 1));
                    let col = self.spec_col(((a.abs() + b.abs()) / 2.0 * 1.4).min(1.0), false);
                    let pen = Pen::new(col.argb(255), 2.0 * s).round();
                    g.line(&pen, ix + iw * k as f32 / 63.0, cy - a * amp, ix + iw * (k + 1) as f32 / 63.0, cy - b * amp);
                }
            }
            "Radial" => {
                let (cx, cy) = (ix + iw / 2.0, iy + ih / 2.0);
                let rmax = iw.min(ih) / 2.0;
                let r0 = rmax * 0.3;
                let spokes = n * 2;
                for i in 0..spokes {
                    let lv = self.bars[if i < n { i } else { spokes - 1 - i }];
                    let a = i as f32 / spokes as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                    let r1 = r0 + (0.06 + lv) * (rmax - r0) * 0.94;
                    let pen = Pen::new(self.spec_col(lv, false).argb(255), (std::f32::consts::TAU * r0 / spokes as f32 * 0.6).max(1.5 * s)).round();
                    g.line(&pen, cx + a.cos() * r0, cy + a.sin() * r0, cx + a.cos() * r1, cy + a.sin() * r1);
                }
            }
            _ => {
                let (ix, iy, ih, bw, gap, segs, step) = self.spec_geom();
                for i in 0..n {
                    let x = ix + i as f32 * (bw + gap);
                    let lit = (self.bars[i] * segs as f32).round() as i32;
                    let cap = ((self.caps[i] * segs as f32).round() as i32).min(segs);
                    for k in 0..segs {
                        let on = k < lit;
                        let is_cap = k + 1 == cap && cap > lit;
                        if !on && !is_cap {
                            continue;
                        }
                        let t = k as f32 / (segs - 1).max(1) as f32;
                        let y = iy + ih - (k + 1) as f32 * step;
                        g.fill_rect(&br(self.spec_col(t, is_cap)), x, y + step * 0.12, bw, step * 0.76);
                    }
                }
            }
        }
    }

    fn draw_volume(&self, g: &Gfx) {
        let (th, s) = (self.th, self.s);
        if self.cfg.minimal && !self.vol_horiz {
            return;
        }
        let retro = th.tex == 8;
        let (gw, r) = ((if retro { 4.0 } else { 3.0 } * s).max(2.0), 5.0 * s);
        let ok = self.vol >= 0.0;
        let vr = self.vol_rect;
        let groove = Brush::solid(if retro { Col(0, 0, 0) } else { th.bg.mix(th.title, 0.22) }.argb(255));
        let off = Brush::solid(th.bg.mix(th.sub, 0.6).argb(255));
        let knob = |cx: f32, cy: f32, vert: bool| {
            let (kw, kh) = if vert { (r * 2.0, r * 1.3) } else { (r * 1.3, r * 2.0) };
            let (x, y, m) = ((cx - kw / 2.0).round(), (cy - kh / 2.0).round(), s.max(1.0));
            g.fill_rect(&Brush::solid(Col(18, 20, 28).argb(255)), x, y, kw, kh);
            g.fill_rect(&Brush::solid(Col(200, 206, 220).argb(255)), x, y, kw - m, kh - m);
            g.fill_rect(&Brush::solid(Col(128, 134, 150).argb(255)), x + m, y + m, kw - 2.0 * m, kh - 2.0 * m);
        };
        let ramp = |t: f32| {
            const R: [(u8, u8, u8); 4] = [(24, 132, 8), (189, 222, 41), (222, 165, 24), (239, 49, 16)];
            let f = t.clamp(0.0, 1.0) * 3.0;
            let i = (f as usize).min(2);
            let (a, b) = (R[i], R[i + 1]);
            Col(a.0, a.1, a.2).mix(Col(b.0, b.1, b.2), f - i as f32)
        };
        if self.vol_horiz {
            let cy = vr.y + vr.h / 2.0;
            let (a0, a1) = (vr.x + r, vr.x + vr.w - r);
            let tx = if ok { a0 + (a1 - a0) * self.vol } else { a0 };
            g.fill_rect(&groove, a0, cy - gw / 2.0, a1 - a0, gw);
            if ok {
                if retro {
                    let n = 14;
                    for q in 0..n {
                        let (x0, x1) = (a0 + (tx - a0) * q as f32 / n as f32, a0 + (tx - a0) * (q + 1) as f32 / n as f32);
                        g.fill_rect(&Brush::solid(ramp((x0 - a0) / (a1 - a0)).argb(255)), x0, cy - gw / 2.0, x1 - x0 + 0.5, gw);
                    }
                    knob(tx, cy, false);
                } else {
                    g.fill_rect(&Brush::solid(th.accent.argb(255)), a0, cy - gw / 2.0, tx - a0, gw);
                    g.fill_ellipse(&Brush::solid(th.title.argb(255)), tx - r, cy - r, 2.0 * r, 2.0 * r);
                }
            } else {
                g.fill_ellipse(&off, tx - r * 0.6, cy - r * 0.6, r * 1.2, r * 1.2);
            }
            return;
        }
        let cx = vr.x + vr.w / 2.0;
        let (a0, a1) = (self.vol_top + r, self.vol_bottom - r);
        let p0 = if ok { a1 - (a1 - a0) * self.vol } else { a1 };
        g.fill_rect(&groove, cx - gw / 2.0, a0, gw, a1 - a0);
        if ok {
            if retro {
                let n = 14;
                for q in 0..n {
                    let (y1, y0) = (a1 - (a1 - p0) * q as f32 / n as f32, a1 - (a1 - p0) * (q + 1) as f32 / n as f32);
                    g.fill_rect(&Brush::solid(ramp((a1 - y1) / (a1 - a0)).argb(255)), cx - gw / 2.0, y0, gw, y1 - y0 + 0.5);
                }
                knob(cx, p0, true);
            } else {
                g.fill_rect(&Brush::solid(th.accent.argb(255)), cx - gw / 2.0, p0, gw, a1 - p0);
                g.fill_ellipse(&Brush::solid(th.title.argb(255)), cx - r, p0 - r, 2.0 * r, 2.0 * r);
            }
        } else {
            g.fill_ellipse(&off, cx - r * 0.6, p0 - r * 0.6, r * 1.2, r * 1.2);
        }
    }

    fn vol_from(&mut self, p: (i32, i32)) {
        let r = 5.0 * self.s;
        let vr = self.vol_rect;
        self.vol = if self.vol_horiz {
            ((p.0 as f32 - vr.x - r) / (vr.w - 2.0 * r)).clamp(0.0, 1.0)
        } else {
            ((self.vol_bottom - r - p.1 as f32) / (self.vol_bottom - self.vol_top - 2.0 * r)).clamp(0.0, 1.0)
        };
        self.vol_hold = now_ms() + 1500;
        media::vol_set(self.vol);
        self.present();
    }

    fn vol_hit(&self, p: (i32, i32)) -> bool {
        if !self.vol_on() || self.vol < 0.0 {
            return false;
        }
        let (x, y) = (p.0 as f32, p.1 as f32);
        let r = self.vol_rect;
        if self.cfg.minimal {
            return self.vol_horiz && x >= r.x && x < r.x + r.w && y >= r.y - 4.0 * self.s && y < r.y + r.h + 4.0 * self.s;
        }
        x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
    }

    fn draw_button(&self, g: &Gfx, i: usize) {
        let th = self.th;
        let (bx, by, bw, bh) = self.btn[i];
        let ic = bh as f32 * 0.42;
        let (cx, cy) = (bx as f32 + bw as f32 / 2.0, by as f32 + bh as f32 / 2.0);
        let bar = (ic * 0.22).max(1.5);
        let hov = self.hover == i as i32;
        let retro = th.tex == 8;
        let br = Brush::solid(if retro { Col(10, 12, 18) } else if hov { th.title } else { th.sub }.argb(255));
        if retro {
            let m = self.s.max(1.0);
            let (x, y, w, h) = (bx as f32 + m, by as f32 + m, bw as f32 - 2.0 * m, bh as f32 - 2.0 * m);
            g.fill_rect(&Brush::solid(Col(18, 20, 28).argb(255)), x, y, w, h);
            g.fill_rect(&Brush::solid(Col(190, 196, 212).argb(255)), x, y, w - m, h - m);
            g.fill_rect(&Brush::solid(if hov { Col(150, 156, 172) } else { Col(116, 122, 138) }.argb(255)), x + m, y + m, w - 2.0 * m, h - 2.0 * m);
        } else if hov {
            g.fill_ellipse(&Brush::solid(th.sub.argb(40)), bx as f32, by as f32, bw as f32, bh as f32);
        }
        let h2 = ic / 2.0;
        if i >= 3 {
            let on = if i == 3 { self.modes.shuffle == 1 } else { self.modes.repeat > 0 };
            let col = if retro {
                if on { Col(0, 150, 0) } else { Col(60, 66, 82) }
            } else if on {
                th.accent
            } else if hov {
                th.title
            } else {
                th.sub.mix(th.bg, 0.45)
            };
            let b2 = Brush::solid(col.argb(255));
            let pen = Pen::new(col.argb(255), (bar * 0.85).max(1.2)).round();
            let ah = ic * 0.34;
            if i == 3 {
                for (y0, y1) in [(cy + h2 * 0.65, cy - h2 * 0.65), (cy - h2 * 0.65, cy + h2 * 0.65)] {
                    g.line(&pen, cx - h2, y0, cx + h2 - ah, y1);
                    g.fill_poly(&b2, &[pf(cx + h2, y1), pf(cx + h2 - ah, y1 - ah * 0.8), pf(cx + h2 - ah, y1 + ah * 0.8)]);
                }
            } else {
                g.draw_path(&pen, &Path::round(rf(cx - h2, cy - h2 * 0.6, ic, ic * 0.6), ic * 0.22));
                g.fill_poly(&b2, &[pf(cx + h2 * 0.2 + ah, cy - h2 * 0.6), pf(cx + h2 * 0.2, cy - h2 * 0.6 - ah * 0.8), pf(cx + h2 * 0.2, cy - h2 * 0.6 + ah * 0.8)]);
                if self.modes.repeat == 1 {
                    g.fill_rect(&b2, cx - bar * 0.4, cy - h2 * 0.35, bar * 0.8, ic * 0.35);
                }
            }
            return;
        }
        if i == 0 {
            g.fill_rect(&br, cx - h2, cy - h2, bar, ic);
            g.fill_poly(&br, &[pf(cx + h2, cy - h2), pf(cx + h2, cy + h2), pf(cx - h2 + bar, cy)]);
        } else if i == 2 {
            g.fill_rect(&br, cx + h2 - bar, cy - h2, bar, ic);
            g.fill_poly(&br, &[pf(cx - h2, cy - h2), pf(cx - h2, cy + h2), pf(cx + h2 - bar, cy)]);
        } else if self.state == 2 {
            g.fill_rect(&br, cx - h2, cy - h2, ic * 0.35, ic);
            g.fill_rect(&br, cx + ic * 0.15, cy - h2, ic * 0.35, ic);
        } else {
            g.fill_poly(&br, &[pf(cx - h2, cy - h2), pf(cx - h2, cy + h2), pf(cx + h2, cy)]);
        }
    }

    fn present(&mut self) {
        self.base_dirty = true;
        self.render();
    }

    fn art_level(&self, now: i64) -> f32 {
        if self.state != 2 || self.prog_dur <= 0 {
            return 1.0;
        }
        let rem = self.prog_dur - self.prog_pos - (now - self.prog_at);
        (rem as f32 / END_MS as f32).clamp(0.0, 1.0)
    }

    fn fade_active(&self) -> bool {
        self.is_shown && self.has_art && !self.spec_live && (self.art_prev.is_some() || (self.state == 2 && self.prog_dur > 0 && self.art_level(now_ms()) < 1.0))
    }

    fn draw_cover(&self, dst: &mut [u32]) {
        let now = now_ms();
        let ramp = ((now - self.art_t0) as f32 / FADE_MS as f32).clamp(0.0, 1.0);
        let lv = if self.art_prev.is_some() { ramp } else { ramp * self.art_level(now) };
        let ar = self.art_rect();
        let (ox, oy) = (ar.x.round() as i32, ar.y.round() as i32);
        let mut layers = Vec::new();
        if let Some(p) = &self.art_prev {
            layers.push((p, self.art_prev_lv * (1.0 - ramp)));
        }
        if let Some(a) = &self.art {
            layers.push((a, lv));
        }
        for (img, k) in layers {
            let w = img.bmp.size().0 as i32;
            let m = (k.clamp(0.0, 1.0) * 256.0) as u32;
            for (i, &sp) in img.px.iter().enumerate() {
                let (x, y) = (ox + i as i32 % w, oy + i as i32 / w);
                if x < 0 || y < 0 || x >= self.w || y >= self.h {
                    continue;
                }
                let d = &mut dst[(y * self.w + x) as usize];
                let ch = |sh: u32| ((sp >> sh) & 255) * m >> 8;
                let sa = ch(24);
                let inv = 256 - sa;
                let mix = |sh: u32| (ch(sh) + (((*d >> sh) & 255) * inv >> 8)).min(255);
                *d = mix(24) << 24 | mix(16) << 16 | mix(8) << 8 | mix(0);
            }
        }
    }

    fn fade_step(&mut self) {
        if self.art_prev.is_some() && now_ms() - self.art_t0 >= FADE_MS {
            self.art_prev = None;
        }
        let need = self.fade_active();
        if need != self.fade_timer {
            self.fade_timer = need;
            unsafe {
                if need {
                    SetTimer(Some(self.hwnd), 5, 33, None);
                } else {
                    let _ = KillTimer(Some(self.hwnd), 5);
                }
            }
        }
    }

    fn render(&mut self) {
        if !self.is_shown || self.surf.is_none() {
            return;
        }
        self.fade_step();
        if self.base_dirty {
            self.draw_static(&self.sbuf.as_ref().unwrap().g);
            self.base_dirty = false;
        }
        let (sb, fb) = (self.sbuf.as_ref().unwrap(), self.surf.as_ref().unwrap());
        fb.g.quality(if self.th.tex == 8 { 1 } else { 4 });
        fb.px().copy_from_slice(sb.px());
        if self.spec_live {
            self.draw_spec(&fb.g);
        } else {
            self.draw_cover(fb.px());
        }
        self.draw_progress(&fb.g);
        self.draw_strip(&fb.g, 0, self.box1);
        if !self.cfg.minimal {
            self.draw_strip(&fb.g, 1, self.box2);
        }
        if let Some(p) = &self.snap {
            fb.save_png(p);
        }
        fb.layered(self.hwnd, self.pos.0, self.pos.1, ((self.cfg.opacity * 255.0) as i32).clamp(10, 255) as u8);
    }

    fn find_game(&mut self) {
        let mut st = Find { cache: &mut self.known, found: HWND::default() };
        if st.cache.len() > 256 {
            st.cache.clear();
        }
        unsafe {
            let _ = EnumWindows(Some(enum_game), LPARAM(&mut st as *mut _ as isize));
        }
        self.game_hwnd = st.found;
    }

    fn follow_foreground(&mut self) {
        unsafe {
            let fg = GetForegroundWindow();
            if fg == self.game_hwnd || fg.0.is_null() {
                return;
            }
            if self.known.len() > 256 {
                self.known.clear();
            }
            let mut st = Find { cache: &mut self.known, found: HWND::default() };
            if is_game_window(&mut st, fg) {
                self.game_hwnd = fg;
            }
        }
    }

    fn tick(&mut self) {
        unsafe {
            if self.game_hwnd.0.is_null() || !IsWindow(Some(self.game_hwnd)).as_bool() {
                self.game_hwnd = HWND::default();
                self.find_game();
            }
            self.follow_foreground();
            let (mut want, mut up) = (false, false);
            if !self.game_hwnd.0.is_null() && !IsIconic(self.game_hwnd).as_bool() && IsWindowVisible(self.game_hwnd).as_bool() {
                let mut rc = RECT::default();
                let _ = GetClientRect(self.game_hwnd, &mut rc);
                let mut o = POINT { x: 0, y: 0 };
                let _ = ClientToScreen(self.game_hwnd, &mut o);
                (self.game_x, self.game_y, self.game_w, self.game_h) = (o.x, o.y, rc.right, rc.bottom);
                self.game_cx = o.x + rc.right / 2;
                self.game_cy = o.y + rc.bottom / 2;
                up = rc.right > 0;
                want = up;
            }
            if up != self.game_up {
                self.game_up = up;
                if up {
                    media::POLL_ON.set();
                } else {
                    media::POLL_ON.reset();
                    trim();
                }
            }
            let ms = if self.game_hwnd.0.is_null() { 5000 } else { 500 };
            if ms != self.tick_ms {
                self.tick_ms = ms;
                SetTimer(Some(self.hwnd), 1, ms, None);
            }
            if now_ms() >= self.next_trim {
                self.next_trim = now_ms() + 120000;
                trim();
            }
            if want {
                let p = if self.dragging { self.pos } else { self.placed() };
                if self.owner_hwnd != self.game_hwnd {
                    SetWindowLongPtrW(self.hwnd, GWLP_HWNDPARENT, self.game_hwnd.0 as isize);
                    self.owner_hwnd = self.game_hwnd;
                    if self.is_shown {
                        let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    }
                }
                let moved = p != self.pos;
                self.pos = p;
                if !self.is_shown {
                    self.is_shown = true;
                    let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                    self.update_anim();
                    self.present();
                } else if moved {
                    self.present();
                }
            } else if self.is_shown {
                self.is_shown = false;
                self.inside = false;
                self.anim_on = false;
                let _ = KillTimer(Some(self.hwnd), 2);
                let _ = ShowWindow(self.hwnd, SW_HIDE);
            }
            self.spec_sync();
        }
    }

    fn hit_button(&self, p: (i32, i32)) -> i32 {
        if !self.show_ctl || !self.have_track || self.cfg.controls == "Never" || (self.cfg.controls == "Mouseover" && !self.inside) {
            return -1;
        }
        for i in 0..5 {
            if !self.btn_vis(i) {
                continue;
            }
            let (x, y, w, h) = self.btn[i];
            if p.0 >= x && p.0 < x + w && p.1 >= y && p.1 < y + h {
                return i as i32;
            }
        }
        -1
    }

    fn cursor(&self) -> (i32, i32) {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        (p.x, p.y)
    }

    pub fn show_menu(&mut self, x: i32, y: i32) {
        ui::popup_show(&["Settings...", "Help & About...", "Start with Windows", "Exit"], vec![false, false, autostart_on(), false], -1, 1, x, y, 0);
    }

    pub fn on_popup(&mut self, tag: i32, idx: i32) {
        if tag == 1 {
            match idx {
                0 => ui::open_settings(true),
                1 => ui::help_about(),
                2 => set_autostart(!autostart_on()),
                _ => self.quit(),
            }
        } else {
            ui::combo_pick(tag - 100, idx);
        }
    }

    fn quit(&mut self) {
        unsafe {
            let mut nid = NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: self.hwnd, uID: 1, ..Default::default() };
            let _ = Shell_NotifyIconW(NIM_DELETE, &mut nid);
            PostQuitMessage(0);
        }
    }

    fn add_tray(&self) {
        unsafe {
            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.hwnd,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: WM_TRAY,
                hIcon: ui::app_icon(GetSystemMetrics(SM_CXSMICON)),
                ..Default::default()
            };
            for (i, c) in "Tavern Jukebox".encode_utf16().enumerate() {
                nid.szTip[i] = c;
            }
            let _ = Shell_NotifyIconW(NIM_ADD, &mut nid);
        }
    }

    fn apply_state(&mut self) {
        let u = {
            let mut g = media::SHARED.lock().unwrap();
            (g.text.take(), g.cover.take(), g.vol.take(), g.prog.take(), g.modes.take())
        };
        if let Some(v) = u.2 {
            self.set_vol(v);
        }
        if let Some(m) = u.4 {
            let lay = (m.can_shuffle, m.can_repeat) != (self.modes.can_shuffle, self.modes.can_repeat);
            self.modes = m;
            if lay {
                self.relayout();
            } else {
                self.present();
            }
        }
        if let Some((st, ti, ar)) = u.0 {
            self.set_text(st, ti, ar);
            self.spec_sync();
        }
        if let Some(px) = u.1 {
            let now = now_ms();
            let lv = self.art_level(now);
            let old = self.art.take();
            self.cover = px.map(|p| Img::new(p, 256, 256));
            self.relayout();
            self.art_prev = old;
            self.art_prev_lv = lv;
            self.art_t0 = now;
        }
        if let Some((p, d)) = u.3 {
            self.prog_pos = p;
            self.prog_dur = d;
            self.prog_at = now_ms();
            self.prog_sync();
            self.render();
        }
    }
}

const GAME_EXES: [&str; 7] = ["wow.exe", "wowb.exe", "wowt.exe", "wowclassic.exe", "wowclassicb.exe", "wowclassict.exe", "wow-64.exe"];

struct Find<'a> {
    cache: &'a mut Vec<(u32, bool)>,
    found: HWND,
}

unsafe fn is_game(st: &mut Find, pid: u32) -> bool {
    if let Some(e) = st.cache.iter().find(|e| e.0 == pid) {
        return e.1;
    }
    let mut good = false;
    if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok() {
            let p = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
            let exe = p.rsplit('\\').next().unwrap_or("");
            good = GAME_EXES.contains(&exe);
        }
        let _ = CloseHandle(h);
    }
    st.cache.push((pid, good));
    good
}

unsafe fn is_game_window(st: &mut Find, h: HWND) -> bool {
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).map_or(true, |o| o.0.is_null()) && is_game(st, pid) && GetWindowTextLengthW(h) > 0
}

unsafe extern "system" fn enum_game(h: HWND, lp: LPARAM) -> windows::core::BOOL {
    let st = &mut *(lp.0 as *mut Find);
    if is_game_window(st, h) {
        st.found = h;
        return windows::core::BOOL(0);
    }
    windows::core::BOOL(1)
}

fn trim() {
    unsafe {
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

fn autostart_on() -> bool {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, KEY_READ, &mut k).is_err() {
            return false;
        }
        let r = RegQueryValueExW(k, RUN_NAME, None, None, None, None).is_ok();
        let _ = RegCloseKey(k);
        r
    }
}

fn set_autostart(on: bool) {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, KEY_WRITE, &mut k).is_err() {
            return;
        }
        if on {
            let v = wz(&format!("\"{}\"", std::env::current_exe().unwrap().display()));
            let _ = RegSetValueExW(k, RUN_NAME, None, REG_SZ, Some(std::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * 2)));
        } else {
            let _ = RegDeleteValueW(k, RUN_NAME);
        }
        let _ = RegCloseKey(k);
    }
}

unsafe extern "system" fn card_proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if APP.is_null() {
        return DefWindowProcW(h, m, wp, lp);
    }
    let a = app();
    match m {
        WM_MOUSEACTIVATE => LRESULT(3),
        WM_CLOSE => {
            a.quit();
            LRESULT(0)
        }
        WM_TIMER => {
            if wp.0 == 1 {
                a.tick();
            } else if wp.0 == 3 {
                a.spec_frame();
            } else {
                a.render();
            }
            LRESULT(0)
        }
        media::WM_STATE => {
            a.apply_state();
            LRESULT(0)
        }
        WM_TRAY => {
            match (lp.0 & 0xFFFF) as u32 {
                WM_RBUTTONUP => {
                    let c = a.cursor();
                    a.show_menu(c.0, c.1);
                }
                WM_LBUTTONDBLCLK => ui::open_settings(true),
                _ => {}
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let p = (lo(lp), hi(lp));
            if !a.inside {
                a.inside = true;
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                a.present();
            }
            if a.vol_drag {
                a.vol_from(p);
            } else if a.dragging {
                a.pos = (a.pos.0 + p.0 - a.drag_cursor.0, a.pos.1 + p.1 - a.drag_cursor.1);
                a.present();
            } else {
                let hb = a.hit_button(p);
                let ph = a.prog_hit(p).is_some();
                if hb != a.hover || ph != a.prog_hover {
                    a.hover = hb;
                    a.prog_hover = ph;
                    a.present();
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            a.inside = false;
            a.hover = -1;
            a.prog_hover = false;
            a.present();
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let c = a.cursor();
            a.show_menu(c.0, c.1);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let p = (lo(lp), hi(lp));
            if a.vol_hit(p) {
                a.vol_drag = true;
                SetCapture(h);
                a.vol_from(p);
                return LRESULT(0);
            }
            if let Some(f) = a.prog_hit(p) {
                let ms = (f * a.prog_dur as f32) as i64;
                a.prog_pos = ms;
                a.prog_at = now_ms();
                media::seek(ms);
                a.render();
                return LRESULT(0);
            }
            let i = a.hit_button(p);
            if i >= 0 {
                match i {
                    3 => {
                        let v = a.modes.shuffle != 1;
                        a.modes.shuffle = v as i8;
                        media::set_mode(true, v as i8);
                        a.present();
                    }
                    4 => {
                        let v = [2i8, 0, 1][a.modes.repeat.clamp(0, 2) as usize];
                        a.modes.repeat = v;
                        media::set_mode(false, v);
                        a.present();
                    }
                    _ => media::send(["prev", "toggle", "next"][i as usize]),
                }
                return LRESULT(0);
            }
            if a.cfg.locked {
                return LRESULT(0);
            }
            a.dragging = true;
            a.drag_cursor = p;
            SetCapture(h);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if a.vol_drag {
                a.vol_drag = false;
                let _ = ReleaseCapture();
            } else if a.dragging {
                a.dragging = false;
                let _ = ReleaseCapture();
                let an = a.anchor_of(&a.cfg.anchor, a.pos);
                a.cfg.off_x = an.0 - a.game_cx;
                a.cfg.off_y = an.1 - a.game_cy;
                a.cfg.save();
            }
            LRESULT(0)
        }
        _ => {
            if m == a.taskbar_msg && m != 0 {
                a.add_tray();
            }
            DefWindowProcW(h, m, wp, lp)
        }
    }
}

fn main() {
    unsafe {
        let _ = SetProcessDPIAware();
        let exe = std::env::current_exe().unwrap();
        let dir = exe.parent().unwrap().to_path_buf();
        let err_file = dir.join("TavernJukebox-error.log");
        let ef = err_file.clone();
        std::panic::set_hook(Box::new(move |i| {
            let _ = std::fs::write(&ef, format!("{}\r\n", i));
        }));
        let id: String = format!("{}\\", dir.display()).to_lowercase().chars().map(|c| if c == '\\' || c == ':' { '_' } else { c }).collect();
        let name = wz(&format!("Local\\TavernJukebox-{}", id));
        let _mx = CreateMutexW(None, true, PCWSTR(name.as_ptr()));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        let args: Vec<String> = std::env::args().collect();
        let (mut snap, mut layout, mut open_settings, mut open_menu) = (None, None, false, false);
        for (i, a) in args.iter().enumerate() {
            match a.as_str() {
                "-snap" => snap = args.get(i + 1).cloned(),
                "-layout" => layout = args.get(i + 1).cloned(),
                "-demo" => {
                    media::DEMO.store(true, Relaxed);
                    if let Some(ms) = args.get(i + 1).and_then(|s| s.parse().ok()) {
                        media::DEMO_MS.store(ms, Relaxed);
                    }
                    media::init_demo();
                }
                "-settings" => open_settings = true,
                "-menu" => open_menu = true,
                _ => {}
            }
        }
        startup();
        let cfg = Cfg::load(dir.join("TavernJukebox.ini"));
        ui::register(w!("SOCard"), card_proc, 0);
        let mpx = Box::new([0u32; 1]);
        let mbmp = Bmp::over(1, 1, mpx.as_ptr() as *mut u8);
        let mg = mbmp.gfx();
        mg.quality(4);
        let th = theme::get(&cfg.theme);
        let hwnd = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("SOCard"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, Some(hinst()), None).unwrap();
        let tb: Vec<u16> = wz("TaskbarCreated");
        let a = Box::new(App {
            cfg,
            th,
            dpi: GetDpiForSystem() as f32,
            hwnd,
            mg,
            _mbmp: mbmp,
            _mpx: mpx,
            fmt: Fmt::typographic(),
            fonts: None,
            sc: [Scroller::default(), Scroller::default()],
            btn: [(0, 0, 0, 0); 5],
            modes: media::Modes { shuffle: -1, repeat: -1, can_shuffle: false, can_repeat: false },
            modes_fit: false,
            prog_pos: 0,
            prog_dur: 0,
            prog_at: 0,
            prog_run: false,
            art_prev: None,
            art_prev_lv: 0.0,
            art_t0: i64::MIN / 2,
            fade_timer: false,
            anim: false,
            last_frame: 0,
            s: 1.0,
            pad: 0.0,
            status_y: 0.0,
            status_h: 0.0,
            row_h: 0.0,
            art_size: 0.0,
            text_x: 0.0,
            show_ctl: true,
            show_stat: true,
            vol_drag: false,
            vol: -1.0,
            vol_w: 0.0,
            vol_top: 0.0,
            vol_bottom: 0.0,
            vol_hold: 0,
            vol_rect: rf(0.0, 0.0, 0.0, 0.0),
            vol_horiz: false,
            game_up: false,
            base_dirty: true,
            surf: None,
            sbuf: None,
            paper: None,
            paper_kind: 0,
            paper_rad: 0.0,
            cover: None,
            art: None,
            next_trim: 8000,
            w: 0,
            h: 0,
            state: 0,
            hover: -1,
            prog_hover: false,
            title: String::new(),
            artist: String::new(),
            have_track: false,
            is_shown: false,
            dragging: false,
            inside: false,
            has_art: false,
            ptop: 0.0,
            tb: (0.0, 0.0),
            spec_want: false,
            spec_live: false,
            bars: [0.0; spec::BARS],
            caps: [0.0; spec::BARS],
            holds: [0; spec::BARS],
            box1: rf(0.0, 0.0, 0.0, 0.0),
            box2: rf(0.0, 0.0, 0.0, 0.0),
            pos: (0, 0),
            drag_cursor: (0, 0),
            game_cx: 0,
            game_cy: 0,
            game_x: 0,
            game_y: 0,
            game_w: 0,
            game_h: 0,
            game_hwnd: HWND::default(),
            owner_hwnd: HWND::default(),
            scroll_t0: 0,
            tick_ms: 0,
            anim_on: false,
            clock: Instant::now(),
            settings: None,
            popup: None,
            layout_file: layout,
            snap,
            taskbar_msg: RegisterWindowMessageW(PCWSTR(tb.as_ptr())),
            known: Vec::new(),
        });
        APP = Box::into_raw(a);
        let a = app();
        media::HWND_UI.store(hwnd.0 as isize, Relaxed);
        a.add_tray();
        a.set_text(0, String::new(), String::new());
        std::thread::spawn(media::poll_loop);
        a.tick();
        if open_settings {
            ui::open_settings(false);
        }
        if open_menu {
            a.show_menu(a.game_cx, a.game_cy + 20);
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
