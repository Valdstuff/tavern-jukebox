#![allow(non_snake_case)]
use std::ffi::c_void;

pub type P = *mut c_void;

#[repr(C)]
pub struct StartupInput {
    version: u32,
    cb: P,
    no_thread: i32,
    no_codecs: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PointF {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn rf(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF { x, y, w, h }
}

pub fn pf(x: f32, y: f32) -> PointF {
    PointF { x, y }
}

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: P) -> i32;
    fn GdipCreateFromHDC(hdc: P, g: *mut P) -> i32;
    fn GdipDeleteGraphics(g: P) -> i32;
    fn GdipSetSmoothingMode(g: P, m: i32) -> i32;
    fn GdipSetTextRenderingHint(g: P, m: i32) -> i32;
    fn GdipSetInterpolationMode(g: P, m: i32) -> i32;
    fn GdipSetCompositingMode(g: P, m: i32) -> i32;
    fn GdipSetPixelOffsetMode(g: P, m: i32) -> i32;
    fn GdipGraphicsClear(g: P, c: u32) -> i32;
    fn GdipCreateSolidFill(c: u32, b: *mut P) -> i32;
    fn GdipDeleteBrush(b: P) -> i32;
    fn GdipCreateLineBrush(p1: *const PointF, p2: *const PointF, c1: u32, c2: u32, wrap: i32, b: *mut P) -> i32;
    fn GdipCreateTexture(img: P, wrap: i32, b: *mut P) -> i32;
    fn GdipCreatePen1(c: u32, w: f32, unit: i32, pen: *mut P) -> i32;
    fn GdipDeletePen(p: P) -> i32;
    fn GdipSetPenLineCap197819(p: P, s: i32, e: i32, d: i32) -> i32;
    fn GdipSetPenLineJoin(p: P, j: i32) -> i32;
    fn GdipFillRectangle(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipFillEllipse(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipFillPolygon(g: P, b: P, pts: *const PointF, n: i32, mode: i32) -> i32;
    fn GdipFillPath(g: P, b: P, path: P) -> i32;
    fn GdipDrawPath(g: P, pen: P, path: P) -> i32;
    fn GdipDrawLine(g: P, pen: P, x1: f32, y1: f32, x2: f32, y2: f32) -> i32;
    fn GdipDrawLines(g: P, pen: P, pts: *const PointF, n: i32) -> i32;
    fn GdipCreatePath(mode: i32, p: *mut P) -> i32;
    fn GdipDeletePath(p: P) -> i32;
    fn GdipAddPathArc(p: P, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipAddPathPolygon(p: P, pts: *const PointF, n: i32) -> i32;
    fn GdipAddPathRectangle(p: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipClosePathFigure(p: P) -> i32;
    fn GdipSetClipRect(g: P, x: f32, y: f32, w: f32, h: f32, mode: i32) -> i32;
    fn GdipSetClipPath(g: P, p: P, mode: i32) -> i32;
    fn GdipResetClip(g: P) -> i32;
    fn GdipCreateBitmapFromScan0(w: i32, h: i32, stride: i32, fmt: i32, scan0: *mut u8, b: *mut P) -> i32;
    fn GdipCreateBitmapFromStream(s: P, b: *mut P) -> i32;
    fn GdipGetImageGraphicsContext(img: P, g: *mut P) -> i32;
    fn GdipDisposeImage(img: P) -> i32;
    fn GdipGetImageWidth(img: P, w: *mut u32) -> i32;
    fn GdipGetImageHeight(img: P, h: *mut u32) -> i32;
    fn GdipDrawImageRect(g: P, img: P, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipSaveImageToFile(img: P, path: *const u16, clsid: *const [u8; 16], p: P) -> i32;
    fn GdipCreateFontFamilyFromName(name: *const u16, coll: P, f: *mut P) -> i32;
    fn GdipDeleteFontFamily(f: P) -> i32;
    fn GdipCreateFont(f: P, size: f32, style: i32, unit: i32, font: *mut P) -> i32;
    fn GdipDeleteFont(f: P) -> i32;
    fn GdipGetFontHeight(font: P, g: P, h: *mut f32) -> i32;
    fn GdipStringFormatGetGenericTypographic(f: *mut P) -> i32;
    fn GdipCloneStringFormat(f: P, c: *mut P) -> i32;
    fn GdipSetStringFormatFlags(f: P, flags: i32) -> i32;
    fn GdipDeleteStringFormat(f: P) -> i32;
    fn GdipDrawString(g: P, s: *const u16, len: i32, font: P, r: *const RectF, fmt: P, b: P) -> i32;
    fn GdipMeasureString(g: P, s: *const u16, len: i32, font: P, r: *const RectF, fmt: P, out: *mut RectF, cp: *mut i32, lines: *mut i32) -> i32;
}

pub fn startup() {
    let inp = StartupInput { version: 1, cb: std::ptr::null_mut(), no_thread: 0, no_codecs: 0 };
    let mut tok = 0usize;
    unsafe { GdiplusStartup(&mut tok, &inp, std::ptr::null_mut()) };
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

pub fn wz(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub const PF_PARGB: i32 = 0xE200B;

#[derive(Clone, Copy)]
pub struct Col(pub u8, pub u8, pub u8);

impl Col {
    pub fn argb(self, a: u8) -> u32 {
        ((a as u32) << 24) | ((self.0 as u32) << 16) | ((self.1 as u32) << 8) | self.2 as u32
    }
    pub fn mix(self, o: Col, t: f32) -> Col {
        let f = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
        Col(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2))
    }
    pub fn colorref(self) -> u32 {
        self.0 as u32 | ((self.1 as u32) << 8) | ((self.2 as u32) << 16)
    }
    pub fn dark(self) -> bool {
        (self.0.max(self.1).max(self.2) as f32 + self.0.min(self.1).min(self.2) as f32) / 510.0 < 0.5
    }
}

pub struct Brush(pub P);
impl Brush {
    pub fn solid(c: u32) -> Brush {
        let mut b = std::ptr::null_mut();
        unsafe { GdipCreateSolidFill(c, &mut b) };
        Brush(b)
    }
    pub fn vgrad(x: f32, y0: f32, y1: f32, c0: u32, c1: u32) -> Brush {
        let mut b = std::ptr::null_mut();
        unsafe { GdipCreateLineBrush(&pf(x, y0), &pf(x, y1), c0, c1, 0, &mut b) };
        Brush(b)
    }
    pub fn texture(img: &Bmp) -> Brush {
        let mut b = std::ptr::null_mut();
        unsafe { GdipCreateTexture(img.0, 0, &mut b) };
        Brush(b)
    }
}
impl Drop for Brush {
    fn drop(&mut self) {
        unsafe { GdipDeleteBrush(self.0) };
    }
}

pub struct Pen(pub P);
impl Pen {
    pub fn new(c: u32, w: f32) -> Pen {
        let mut p = std::ptr::null_mut();
        unsafe { GdipCreatePen1(c, w, 2, &mut p) };
        Pen(p)
    }
    pub fn round(self) -> Pen {
        unsafe {
            GdipSetPenLineCap197819(self.0, 2, 2, 0);
            GdipSetPenLineJoin(self.0, 2);
        }
        self
    }
}
impl Drop for Pen {
    fn drop(&mut self) {
        unsafe { GdipDeletePen(self.0) };
    }
}

pub struct Path(pub P);
impl Path {
    pub fn new() -> Path {
        let mut p = std::ptr::null_mut();
        unsafe { GdipCreatePath(0, &mut p) };
        Path(p)
    }
    pub fn rect(r: RectF) -> Path {
        let p = Path::new();
        unsafe { GdipAddPathRectangle(p.0, r.x, r.y, r.w, r.h) };
        p
    }
    pub fn poly(pts: &[PointF]) -> Path {
        let p = Path::new();
        unsafe { GdipAddPathPolygon(p.0, pts.as_ptr(), pts.len() as i32) };
        p
    }
    pub fn round(r: RectF, rad: f32) -> Path {
        if rad < 1.0 {
            return Path::rect(r);
        }
        let p = Path::new();
        let d = rad * 2.0;
        unsafe {
            GdipAddPathArc(p.0, r.x, r.y, d, d, 180.0, 90.0);
            GdipAddPathArc(p.0, r.x + r.w - d, r.y, d, d, 270.0, 90.0);
            GdipAddPathArc(p.0, r.x + r.w - d, r.y + r.h - d, d, d, 0.0, 90.0);
            GdipAddPathArc(p.0, r.x, r.y + r.h - d, d, d, 90.0, 90.0);
            GdipClosePathFigure(p.0);
        }
        p
    }
}
impl Drop for Path {
    fn drop(&mut self) {
        unsafe { GdipDeletePath(self.0) };
    }
}

pub struct Font(pub P);
impl Font {
    pub fn new(name: &str, px: f32, style: i32) -> Font {
        let mut fam = std::ptr::null_mut();
        let mut f = std::ptr::null_mut();
        unsafe {
            GdipCreateFontFamilyFromName(wz(name).as_ptr(), std::ptr::null_mut(), &mut fam);
            GdipCreateFont(fam, px, style, 2, &mut f);
            GdipDeleteFontFamily(fam);
        }
        Font(f)
    }
    pub fn height(&self, g: &Gfx) -> f32 {
        let mut h = 0f32;
        unsafe { GdipGetFontHeight(self.0, g.0, &mut h) };
        h
    }
}
impl Drop for Font {
    fn drop(&mut self) {
        unsafe { GdipDeleteFont(self.0) };
    }
}

pub struct Fmt(pub P);
impl Fmt {
    pub fn typographic() -> Fmt {
        let mut g = std::ptr::null_mut();
        let mut c = std::ptr::null_mut();
        unsafe {
            GdipStringFormatGetGenericTypographic(&mut g);
            GdipCloneStringFormat(g, &mut c);
            GdipSetStringFormatFlags(c, 0x4 | 0x800 | 0x1000 | 0x2000 | 0x4000);
        }
        Fmt(c)
    }
}
impl Drop for Fmt {
    fn drop(&mut self) {
        unsafe { GdipDeleteStringFormat(self.0) };
    }
}

pub struct Bmp(pub P);
impl Bmp {
    pub fn over(w: i32, h: i32, bits: *mut u8) -> Bmp {
        let mut b = std::ptr::null_mut();
        unsafe { GdipCreateBitmapFromScan0(w, h, w * 4, PF_PARGB, bits, &mut b) };
        Bmp(b)
    }
    pub fn from_stream(s: P) -> Option<Bmp> {
        let mut b = std::ptr::null_mut();
        let r = unsafe { GdipCreateBitmapFromStream(s, &mut b) };
        if r == 0 && !b.is_null() { Some(Bmp(b)) } else { None }
    }
    pub fn gfx(&self) -> Gfx {
        let mut g = std::ptr::null_mut();
        unsafe { GdipGetImageGraphicsContext(self.0, &mut g) };
        Gfx(g)
    }
    pub fn size(&self) -> (u32, u32) {
        let (mut w, mut h) = (0u32, 0u32);
        unsafe {
            GdipGetImageWidth(self.0, &mut w);
            GdipGetImageHeight(self.0, &mut h);
        }
        (w, h)
    }
    pub fn save_png(&self, path: &str) {
        let png: [u8; 16] = [0x06, 0xF4, 0x7C, 0x55, 0x04, 0x1A, 0xD3, 0x11, 0x9A, 0x73, 0x00, 0x00, 0xF8, 0x1E, 0xF3, 0x2E];
        unsafe { GdipSaveImageToFile(self.0, wz(path).as_ptr(), &png, std::ptr::null_mut()) };
    }
}
impl Drop for Bmp {
    fn drop(&mut self) {
        unsafe { GdipDisposeImage(self.0) };
    }
}

pub struct Gfx(pub P);
impl Gfx {
    pub fn from_hdc(hdc: P) -> Gfx {
        let mut g = std::ptr::null_mut();
        unsafe { GdipCreateFromHDC(hdc, &mut g) };
        Gfx(g)
    }
    pub fn quality(&self, text_hint: i32) {
        unsafe {
            GdipSetSmoothingMode(self.0, 4);
            GdipSetTextRenderingHint(self.0, text_hint);
        }
    }
    pub fn bicubic(&self) {
        unsafe {
            GdipSetInterpolationMode(self.0, 7);
            GdipSetPixelOffsetMode(self.0, 4);
        }
    }
    pub fn clear(&self, c: u32) {
        unsafe { GdipGraphicsClear(self.0, c) };
    }
    pub fn fill_rect(&self, b: &Brush, x: f32, y: f32, w: f32, h: f32) {
        unsafe { GdipFillRectangle(self.0, b.0, x, y, w, h) };
    }
    pub fn fill_ellipse(&self, b: &Brush, x: f32, y: f32, w: f32, h: f32) {
        unsafe { GdipFillEllipse(self.0, b.0, x, y, w, h) };
    }
    pub fn fill_poly(&self, b: &Brush, pts: &[PointF]) {
        unsafe { GdipFillPolygon(self.0, b.0, pts.as_ptr(), pts.len() as i32, 0) };
    }
    pub fn fill_path(&self, b: &Brush, p: &Path) {
        unsafe { GdipFillPath(self.0, b.0, p.0) };
    }
    pub fn draw_path(&self, pen: &Pen, p: &Path) {
        unsafe { GdipDrawPath(self.0, pen.0, p.0) };
    }
    pub fn line(&self, pen: &Pen, x1: f32, y1: f32, x2: f32, y2: f32) {
        unsafe { GdipDrawLine(self.0, pen.0, x1, y1, x2, y2) };
    }
    pub fn lines(&self, pen: &Pen, pts: &[PointF]) {
        unsafe { GdipDrawLines(self.0, pen.0, pts.as_ptr(), pts.len() as i32) };
    }
    pub fn clip_rect(&self, r: RectF) {
        unsafe { GdipSetClipRect(self.0, r.x, r.y, r.w, r.h, 0) };
    }
    pub fn clip_path(&self, p: &Path) {
        unsafe { GdipSetClipPath(self.0, p.0, 0) };
    }
    pub fn reset_clip(&self) {
        unsafe { GdipResetClip(self.0) };
    }
    pub fn image(&self, img: &Bmp, x: f32, y: f32, w: f32, h: f32) {
        unsafe { GdipDrawImageRect(self.0, img.0, x, y, w, h) };
    }
    pub fn copy_mode(&self, on: bool) {
        unsafe { GdipSetCompositingMode(self.0, if on { 1 } else { 0 }) };
    }
    pub fn text(&self, s: &str, font: &Font, x: f32, y: f32, b: &Brush, fmt: Option<&Fmt>) {
        let w = wide(s);
        let r = rf(x, y, 0.0, 0.0);
        unsafe { GdipDrawString(self.0, w.as_ptr(), w.len() as i32, font.0, &r, fmt.map_or(std::ptr::null_mut(), |f| f.0), b.0) };
    }
    pub fn text_in(&self, s: &str, font: &Font, r: RectF, b: &Brush, fmt: Option<&Fmt>) {
        let w = wide(s);
        unsafe { GdipDrawString(self.0, w.as_ptr(), w.len() as i32, font.0, &r, fmt.map_or(std::ptr::null_mut(), |f| f.0), b.0) };
    }
    pub fn measure(&self, s: &str, font: &Font, fmt: Option<&Fmt>) -> f32 {
        let w = wide(s);
        let r = rf(0.0, 0.0, 100000.0, 100000.0);
        let mut o = rf(0.0, 0.0, 0.0, 0.0);
        let (mut cp, mut ln) = (0, 0);
        unsafe { GdipMeasureString(self.0, w.as_ptr(), w.len() as i32, font.0, &r, fmt.map_or(std::ptr::null_mut(), |f| f.0), &mut o, &mut cp, &mut ln) };
        o.w
    }
}
impl Drop for Gfx {
    fn drop(&mut self) {
        unsafe { GdipDeleteGraphics(self.0) };
    }
}
