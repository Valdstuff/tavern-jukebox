use std::path::PathBuf;

pub struct Cfg {
    pub scale: f64,
    pub opacity: f64,
    pub font: i32,
    pub status: i32,
    pub width: i32,
    pub buttons: i32,
    pub off_x: i32,
    pub off_y: i32,
    pub theme: String,
    pub anchor: String,
    pub controls: String,
    pub rounded: bool,
    pub art: bool,
    pub art_right: bool,
    pub spectrum: bool,
    pub spec_color: String,
    pub spec_style: String,
    pub progress: bool,
    pub modes_btn: bool,
    pub minimal: bool,
    pub locked: bool,
    pub min_controls: bool,
    pub min_status: bool,
    pub volume: bool,
    pub vol_left: bool,
    pub min_volume: bool,
    pub file: PathBuf,
}

impl Cfg {
    pub fn defaults(file: PathBuf) -> Cfg {
        Cfg {
            scale: 1.0,
            opacity: 0.85,
            font: 14,
            status: 9,
            width: 300,
            buttons: 100,
            off_x: 0,
            off_y: -200,
            theme: crate::theme::DEFAULT.into(),
            anchor: "BOTTOMLEFT".into(),
            controls: "Always".into(),
            rounded: true,
            art: true,
            art_right: false,
            spectrum: false,
            spec_color: "Match theme".into(),
            spec_style: "Bars".into(),
            progress: true,
            modes_btn: true,
            minimal: false,
            locked: false,
            min_controls: true,
            min_status: true,
            volume: true,
            vol_left: false,
            min_volume: false,
            file,
        }
    }

    pub fn reset(&mut self) {
        *self = Cfg::defaults(self.file.clone());
    }

    pub fn load(file: PathBuf) -> Cfg {
        let mut c = Cfg::defaults(file.clone());
        if let Ok(t) = std::fs::read_to_string(&file) {
            for line in t.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    c.set(k.trim(), v.trim());
                }
            }
        }
        c
    }

    fn set(&mut self, k: &str, v: &str) {
        let b = || v.eq_ignore_ascii_case("true");
        match k {
            "Scale" => if let Ok(x) = v.parse() { self.scale = x },
            "Opacity" => if let Ok(x) = v.parse() { self.opacity = x },
            "Font" => if let Ok(x) = v.parse() { self.font = x },
            "Status" => if let Ok(x) = v.parse() { self.status = x },
            "Width" => if let Ok(x) = v.parse() { self.width = x },
            "Buttons" => if let Ok(x) = v.parse() { self.buttons = x },
            "OffX" => if let Ok(x) = v.parse() { self.off_x = x },
            "OffY" => if let Ok(x) = v.parse() { self.off_y = x },
            "Theme" => self.theme = if v == "Retro Player" { "RetroAmp".into() } else if crate::theme::NAMES.contains(&v) { v.into() } else { crate::theme::DEFAULT.into() },
            "Anchor" => self.anchor = v.into(),
            "Controls" => self.controls = v.into(),
            "Rounded" => self.rounded = b(),
            "Art" => self.art = b(),
            "ArtRight" => self.art_right = b(),
            "Spectrum" => self.spectrum = b(),
            "SpecColor" => self.spec_color = v.into(),
            "SpecStyle" => self.spec_style = if matches!(v, "Blob" | "Jelly jukebox" | "Murloc" | "Fish goblin") { "Bars".into() } else { v.into() },
            "Progress" => self.progress = b(),
            "ModesBtn" => self.modes_btn = b(),
            "Minimal" => self.minimal = b(),
            "Locked" => self.locked = b(),
            "MinControls" => self.min_controls = b(),
            "MinStatus" => self.min_status = b(),
            "Volume" => self.volume = b(),
            "VolLeft" => self.vol_left = b(),
            "MinVolume" => self.min_volume = b(),
            _ => {}
        }
    }

    pub fn save(&self) {
        let bs = |b: bool| if b { "True" } else { "False" };
        let t = format!(
            "Scale={}\r\nOpacity={}\r\nFont={}\r\nStatus={}\r\nWidth={}\r\nButtons={}\r\nOffX={}\r\nOffY={}\r\nTheme={}\r\nAnchor={}\r\nControls={}\r\nRounded={}\r\nArt={}\r\nArtRight={}\r\nSpectrum={}\r\nSpecColor={}\r\nMinimal={}\r\nLocked={}\r\nMinControls={}\r\nMinStatus={}\r\nVolume={}\r\nVolLeft={}\r\nMinVolume={}\r\nSpecStyle={}\r\nProgress={}\r\nModesBtn={}\r\n",
            self.scale, self.opacity, self.font, self.status, self.width, self.buttons, self.off_x, self.off_y,
            self.theme, self.anchor, self.controls,
            bs(self.rounded), bs(self.art), bs(self.art_right), bs(self.spectrum), self.spec_color, bs(self.minimal), bs(self.locked),
            bs(self.min_controls), bs(self.min_status), bs(self.volume), bs(self.vol_left), bs(self.min_volume), self.spec_style, bs(self.progress), bs(self.modes_btn)
        );
        let _ = std::fs::write(&self.file, t);
    }

    pub fn vol_on(&self) -> bool {
        if self.minimal { self.min_volume } else { self.volume }
    }
    pub fn vol_strip(&self) -> bool {
        self.volume && !self.minimal
    }
}
