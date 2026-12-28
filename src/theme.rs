use crate::gp::Col;

pub struct Theme {
    pub bg: Col,
    pub border: Col,
    pub title: Col,
    pub sub: Col,
    pub accent: Col,
    pub tex: u8,
    pub frame: f32,
}

pub const DEFAULT: &str = "Plain dark";

pub const NAMES: [&str; 7] = ["Album colours", "Brass", "Leather", "Midnight", "Plain dark", "RetroAmp", "Tavern"];

const MIDNIGHT: Theme = Theme { bg: Col(18, 18, 20), border: Col(69, 69, 79), title: Col(255, 255, 255), sub: Col(176, 176, 184), accent: Col(31, 186, 84), tex: 0, frame: 0.0 };

pub static mut ALBUM: Theme = MIDNIGHT;

pub fn hsv(h: f32, s: f32, v: f32) -> Col {
    let c = v * s;
    let hp = (h / 60.0) % 6.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    Col(((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8)
}

pub fn album_from(px: Option<&[u32]>) {
    let (mut sr, mut sg, mut sb, mut sw, mut ss) = (0f32, 0f32, 0f32, 0f32, 0f32);
    if let Some(p) = px {
        for y in (0..256).step_by(8) {
            for x in (0..256).step_by(8) {
                let c = p[y * 256 + x];
                let (r, g, b) = (((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32);
                let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
                let sat = if mx > 0.0 { (mx - mn) / mx } else { 0.0 };
                let w = sat * sat * mx + 1.0;
                sr += r * w;
                sg += g * w;
                sb += b * w;
                sw += w;
                ss += sat * w;
            }
        }
    }
    let a = unsafe { &mut *std::ptr::addr_of_mut!(ALBUM) };
    if sw == 0.0 {
        *a = MIDNIGHT;
        return;
    }
    let (r, g, b) = (sr / sw, sg / sw, sb / sw);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let s = ss / sw;
    let d = mx - mn;
    let h = if d < 1.0 {
        0.0
    } else if mx == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let h = if h < 0.0 { h + 360.0 } else { h };
    a.bg = hsv(h, (s * 0.75).min(0.55), 0.15);
    a.border = hsv(h, (s * 0.7).min(0.7), 0.5);
    a.title = hsv(h, (s * 0.12).min(0.1), 0.97);
    a.sub = hsv(h, (s * 0.45).min(0.45), 0.76);
    a.accent = if s < 0.12 { hsv(h, 0.0, 0.85) } else { hsv(h, (s * 1.2).clamp(0.4, 0.9), 0.95) };
}

pub fn get(name: &str) -> &'static Theme {
    static T: [Theme; 6] = [
        MIDNIGHT,
        Theme { bg: Col(31, 23, 15), border: Col(176, 135, 61), title: Col(245, 232, 196), sub: Col(179, 153, 102), accent: Col(214, 171, 74), tex: 0, frame: 0.0 },
        Theme { bg: Col(92, 44, 18), border: Col(112, 98, 84), title: Col(255, 240, 210), sub: Col(238, 204, 148), accent: Col(255, 190, 80), tex: 4, frame: 0.0 },
        Theme { bg: Col(24, 24, 24), border: Col(66, 66, 66), title: Col(244, 244, 244), sub: Col(158, 158, 158), accent: Col(214, 214, 214), tex: 0, frame: 0.0 },
        Theme { bg: Col(40, 45, 58), border: Col(112, 120, 142), title: Col(58, 192, 58), sub: Col(46, 156, 46), accent: Col(58, 192, 58), tex: 8, frame: 3.0 },
        Theme { bg: Col(64, 38, 21), border: Col(22, 11, 5), title: Col(246, 234, 208), sub: Col(208, 180, 140), accent: Col(228, 172, 84), tex: 9, frame: 5.0 },
    ];
    match name {
        "Brass" => &T[1],
        "Leather" => &T[5],
        "Tavern" => &T[2],
        "RetroAmp" => &T[4],
        "Album colours" => unsafe { &*std::ptr::addr_of!(ALBUM) },
        "Midnight" => &T[0],
        _ => &T[3],
    }
}
