use crate::gp::{Bmp, Gfx};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicIsize, AtomicU32, Ordering::*};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::{DataReader, IInputStream};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::CreateStreamOnHGlobal;
use windows::Win32::System::Com::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

pub const WM_STATE: u32 = 0x8001;

pub struct Ev {
    m: Mutex<bool>,
    cv: Condvar,
}

impl Ev {
    pub const fn new() -> Ev {
        Ev { m: Mutex::new(false), cv: Condvar::new() }
    }
    pub fn set(&self) {
        *self.m.lock().unwrap() = true;
        self.cv.notify_all();
    }
    pub fn reset(&self) {
        *self.m.lock().unwrap() = false;
    }
    pub fn is_set(&self) -> bool {
        *self.m.lock().unwrap()
    }
    pub fn wait_manual(&self) {
        let mut g = self.m.lock().unwrap();
        while !*g {
            g = self.cv.wait(g).unwrap();
        }
    }
    pub fn wait_auto(&self, ms: u64) {
        let g = self.m.lock().unwrap();
        let (mut g, _) = self.cv.wait_timeout_while(g, Duration::from_millis(ms), |s| !*s).unwrap();
        *g = false;
    }
}

pub static POLL_ON: Ev = Ev::new();
pub static CHANGED: Ev = Ev::new();
pub static NEED_HOOK: AtomicBool = AtomicBool::new(true);
pub static DEMO: AtomicBool = AtomicBool::new(false);
pub static DEMO_MS: AtomicI32 = AtomicI32::new(4000);
pub static VOL_ON: AtomicBool = AtomicBool::new(false);
pub static HWND_UI: AtomicIsize = AtomicIsize::new(0);
static DEMO_SHIFT: AtomicI32 = AtomicI32::new(0);
static DEMO_PAUSED: AtomicBool = AtomicBool::new(false);
static DEMO_OFF: AtomicI64 = AtomicI64::new(0);
static DEMO_SHUF: AtomicI32 = AtomicI32::new(0);
static DEMO_REP: AtomicI32 = AtomicI32::new(0);
static MGR: Mutex<Option<GlobalSystemMediaTransportControlsSessionManager>> = Mutex::new(None);

pub struct Update {
    pub text: Option<(i32, String, String)>,
    pub cover: Option<Option<Vec<u32>>>,
    pub vol: Option<f32>,
    pub prog: Option<(i64, i64)>,
    pub modes: Option<Modes>,
}

#[derive(Clone, Copy, PartialEq)]
pub struct Modes {
    pub shuffle: i8,
    pub repeat: i8,
    pub can_shuffle: bool,
    pub can_repeat: bool,
}

pub static SHARED: Mutex<Update> = Mutex::new(Update { text: None, cover: None, vol: None, prog: None, modes: None });
pub static PROG_ON: AtomicBool = AtomicBool::new(false);
static DEMO_VOL: AtomicU32 = AtomicU32::new(0x3F19999A);

fn post() {
    let h = HWND_UI.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_STATE, WPARAM(0), LPARAM(0));
        }
    }
}

const DEMO_SONGS: [(&str, &str); 6] = [
    ("Neon Harbor", "The Paper Lanterns"),
    ("\u{591C}\u{306E}\u{7A93}", "\u{30DA}\u{30FC}\u{30D1}\u{30FC}\u{30E9}\u{30F3}\u{30BF}\u{30F3}"),
    ("\u{C870}\u{C6A9}\u{D55C} \u{ACFC}\u{C218}\u{C6D0} (Quiet Orchard)", "\u{C885}\u{C774}\u{B4F1}"),
    ("A Very Long Song Title That Keeps Going And Going Until It Has To Scroll Across The Card", "An Artist With A Rather Long Name Collaborating With Many Other Artists"),
    ("Copper Skyline", "Velvet Static"),
    ("\u{422}\u{438}\u{445}\u{430}\u{44F} \u{433}\u{430}\u{432}\u{430}\u{43D}\u{44C}", "\u{411}\u{443}\u{43C}\u{430}\u{436}\u{43D}\u{44B}\u{435} \u{444}\u{43E}\u{43D}\u{430}\u{440}\u{438}"),
];

fn start() -> &'static Instant {
    static S: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    S.get_or_init(Instant::now)
}

fn demo_index() -> usize {
    let ms = start().elapsed().as_millis() as i64;
    let n = DEMO_SONGS.len() as i64;
    (((ms / DEMO_MS.load(Relaxed).max(1) as i64 + DEMO_SHIFT.load(Relaxed) as i64) % n + n) % n) as usize
}

pub fn init_demo() {
    start();
}

pub fn release() {
    *MGR.lock().unwrap() = None;
    NEED_HOOK.store(true, SeqCst);
}

fn spotify() -> Option<GlobalSystemMediaTransportControlsSession> {
    let mut g = MGR.lock().unwrap();
    if g.is_none() {
        let m = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?.join().ok()?;
        let _ = m.SessionsChanged(&TypedEventHandler::new(|_, _| {
            NEED_HOOK.store(true, SeqCst);
            CHANGED.set();
            Ok(())
        }));
        *g = Some(m);
    }
    let sessions = g.as_ref().unwrap().GetSessions().ok()?;
    for s in sessions {
        let Ok(id) = s.SourceAppUserModelId() else { continue };
        if id.to_string().to_lowercase().contains("spotify") {
            if NEED_HOOK.swap(false, SeqCst) {
                let _ = s.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| {
                    CHANGED.set();
                    Ok(())
                }));
                let _ = s.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| {
                    CHANGED.set();
                    Ok(())
                }));
                let _ = s.TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| {
                    CHANGED.set();
                    Ok(())
                }));
            }
            return Some(s);
        }
    }
    None
}

struct Track {
    state: i32,
    title: String,
    artist: String,
    album: String,
    props: Option<GlobalSystemMediaTransportControlsSessionMediaProperties>,
    pos: i64,
    dur: i64,
    modes: Modes,
}

fn read() -> Track {
    let mut t = Track { state: 0, title: String::new(), artist: String::new(), album: String::new(), props: None, pos: -1, dur: 0, modes: Modes { shuffle: -1, repeat: -1, can_shuffle: false, can_repeat: false } };
    if DEMO.load(Relaxed) {
        let s = DEMO_SONGS[demo_index()];
        t.state = if DEMO_PAUSED.load(Relaxed) { 1 } else { 2 };
        t.title = s.0.into();
        t.artist = s.1.into();
        t.album = "demo".into();
        let len = DEMO_MS.load(Relaxed).max(1) as i64;
        t.dur = len;
        t.pos = (start().elapsed().as_millis() as i64 % len + DEMO_OFF.load(Relaxed)).rem_euclid(len);
        t.modes = Modes { shuffle: DEMO_SHUF.load(Relaxed) as i8, repeat: DEMO_REP.load(Relaxed) as i8, can_shuffle: true, can_repeat: true };
        return t;
    }
    let ses = match spotify() {
        Some(s) => s,
        None => return t,
    };
    let props = ses.TryGetMediaPropertiesAsync().ok().and_then(|a| a.join().ok());
    let info = ses.GetPlaybackInfo().ok();
    if let Some(p) = props {
        let playing = info.as_ref().and_then(|i| i.PlaybackStatus().ok()) == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
        t.state = if playing { 2 } else { 1 };
        t.title = p.Title().map(|s| s.to_string()).unwrap_or_default();
        t.artist = p.Artist().map(|s| s.to_string()).unwrap_or_default();
        t.album = p.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();
        t.props = Some(p);
    }
    if PROG_ON.load(Relaxed) {
        if let Ok(tl) = ses.GetTimelineProperties() {
            let ms = |d: windows::Foundation::TimeSpan| d.Duration / 10_000;
            let (a, b, p) = (tl.StartTime().map(ms).unwrap_or(0), tl.EndTime().map(ms).unwrap_or(0), tl.Position().map(ms).unwrap_or(0));
            t.dur = b - a;
            t.pos = p - a;
            if t.state == 2 {
                if let Ok(u) = tl.LastUpdatedTime() {
                    let now = windows::Foundation::DateTime { UniversalTime: unix_100ns() };
                    let el = (now.UniversalTime - u.UniversalTime) / 10_000;
                    if el > 0 && el < 20000 {
                        t.pos += el;
                    }
                }
            }
        }
    }
    if let Some((inf, ct)) = info.and_then(|i| i.Controls().ok().map(|c| (i, c))) {
        t.modes.can_shuffle = ct.IsShuffleEnabled().unwrap_or(false);
        t.modes.can_repeat = ct.IsRepeatEnabled().unwrap_or(false);
        t.modes.shuffle = inf.IsShuffleActive().ok().and_then(|r| r.Value().ok()).map_or(-1, |b| b as i8);
        t.modes.repeat = inf.AutoRepeatMode().ok().and_then(|r| r.Value().ok()).map_or(-1, |m| m.0 as i8);
    }
    t
}

enum Cover {
    Encoded(Vec<u8>),
    Pixels(Vec<u32>),
}

fn cover_of(t: &Track) -> Option<Cover> {
    if DEMO.load(Relaxed) {
        let i = demo_index() as f32;
        let (c0, c1) = ([40.0 + i * 35.0, 90.0, 200.0 - i * 25.0], [230.0 - i * 30.0, 60.0 + i * 20.0, 90.0]);
        let mut v = vec![0u32; 256 * 256];
        for y in 0..256 {
            for x in 0..256 {
                let f = (x + y) as f32 / 510.0;
                let c = |k: usize| (c0[k] + (c1[k] - c0[k]) * f) as u32;
                v[y * 256 + x] = 0xFF000000 | (c(0) << 16) | (c(1) << 8) | c(2);
            }
        }
        return Some(Cover::Pixels(v));
    }
    let th = t.props.as_ref()?.Thumbnail().ok()?;
    let s = th.OpenReadAsync().ok()?.join().ok()?;
    let size = s.Size().ok()? as u32;
    let r = DataReader::CreateDataReader(&s.cast::<IInputStream>().ok()?).ok()?;
    r.LoadAsync(size).ok()?.join().ok()?;
    let mut b = vec![0u8; size as usize];
    r.ReadBytes(&mut b).ok()?;
    Some(Cover::Encoded(b))
}

fn decode(raw: &[u8]) -> Option<Vec<u32>> {
    unsafe {
        let hg = GlobalAlloc(GMEM_MOVEABLE, raw.len()).ok()?;
        let p = GlobalLock(hg);
        std::ptr::copy_nonoverlapping(raw.as_ptr(), p as *mut u8, raw.len());
        let _ = GlobalUnlock(hg);
        let st = CreateStreamOnHGlobal(hg, true).ok()?;
        let img = Bmp::from_stream(st.as_raw())?;
        let mut v = vec![0u32; 256 * 256];
        let dst = Bmp::over(256, 256, v.as_mut_ptr() as *mut u8);
        let g: Gfx = dst.gfx();
        g.bicubic();
        g.image(&img, 0.0, 0.0, 256.0, 256.0);
        drop(g);
        drop(dst);
        Some(v)
    }
}

fn sig(b: &[u8]) -> i64 {
    let mut g = b.len() as i64;
    let mut i = 0;
    while i < b.len() {
        g = g.wrapping_mul(31).wrapping_add(b[i] as i64);
        i += 97;
    }
    g
}

pub fn poll_loop() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut last_key = String::new();
    let mut last_state = -1;
    let mut tries = 0;
    let mut sg = 0i64;
    let mut last_modes = Modes { shuffle: -2, repeat: -2, can_shuffle: false, can_repeat: false };
    loop {
        if !POLL_ON.is_set() {
            release();
            POLL_ON.wait_manual();
        }
        let t = read();
        let key = format!("{}\u{1}{}\u{1}{}", t.title, t.artist, t.album);
        if key != last_key || t.state != last_state {
            if key != last_key {
                tries = 5;
                sg = 0;
            }
            last_key = key;
            last_state = t.state;
            SHARED.lock().unwrap().text = Some((t.state, t.title.clone(), t.artist.clone()));
            post();
        }
        if PROG_ON.load(Relaxed) && t.pos >= 0 {
            SHARED.lock().unwrap().prog = Some((t.pos, t.dur));
            post();
        }
        if t.modes != last_modes {
            last_modes = t.modes;
            SHARED.lock().unwrap().modes = Some(t.modes);
            post();
        }
        if tries > 0 && t.state != 0 {
            tries -= 1;
            let c = cover_of(&t);
            let g = match &c {
                Some(Cover::Encoded(b)) => sig(b),
                Some(Cover::Pixels(p)) => sig(unsafe { std::slice::from_raw_parts(p.as_ptr() as *const u8, p.len() * 4) }),
                None => 0,
            };
            if g != sg {
                sg = g;
                let px = match c {
                    Some(Cover::Encoded(b)) => decode(&b),
                    Some(Cover::Pixels(p)) => Some(p),
                    None => None,
                };
                SHARED.lock().unwrap().cover = Some(px);
                post();
            }
        }
        if VOL_ON.load(Relaxed) {
            let v = vol_get();
            SHARED.lock().unwrap().vol = Some(v);
            post();
        }
        CHANGED.wait_auto(if DEMO.load(Relaxed) || tries > 0 || VOL_ON.load(Relaxed) { 1000 } else { 5000 });
    }
}

pub fn set_mode(shuffle: bool, v: i8) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if DEMO.load(Relaxed) {
            if shuffle {
                DEMO_SHUF.store(v as i32, SeqCst);
            } else {
                DEMO_REP.store(v as i32, SeqCst);
            }
            CHANGED.set();
            return;
        }
        if let Some(s) = spotify() {
            let _ = if shuffle {
                s.TryChangeShuffleActiveAsync(v != 0).and_then(|a| a.join())
            } else {
                s.TryChangeAutoRepeatModeAsync(windows::Media::MediaPlaybackAutoRepeatMode(v as i32)).and_then(|a| a.join())
            };
        }
    });
}

pub fn seek(ms: i64) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if DEMO.load(Relaxed) {
            let len = DEMO_MS.load(Relaxed).max(1) as i64;
            DEMO_OFF.store((ms - start().elapsed().as_millis() as i64 % len).rem_euclid(len), SeqCst);
            CHANGED.set();
            return;
        }
        if let Some(s) = spotify() {
            let _ = s.TryChangePlaybackPositionAsync(ms * 10_000).and_then(|a| a.join());
        }
    });
}

pub fn send(action: &'static str) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if DEMO.load(Relaxed) {
            match action {
                "prev" => DEMO_SHIFT.fetch_sub(1, SeqCst),
                "next" => DEMO_SHIFT.fetch_add(1, SeqCst),
                _ => {
                    DEMO_PAUSED.fetch_xor(true, SeqCst);
                    0
                }
            };
            CHANGED.set();
            return;
        }
        if let Some(s) = spotify() {
            let _ = match action {
                "prev" => s.TrySkipPreviousAsync().and_then(|a| a.join()),
                "next" => s.TrySkipNextAsync().and_then(|a| a.join()),
                _ => s.TryTogglePlayPauseAsync().and_then(|a| a.join()),
            };
        }
    });
}

fn unix_100ns() -> i64 {
    let ft = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    ((ft.dwHighDateTime as i64) << 32) | ft.dwLowDateTime as i64
}

static VOL_PENDING: AtomicU32 = AtomicU32::new(u32::MAX);
static VOL_BUSY: AtomicBool = AtomicBool::new(false);
static KNOWN: Mutex<Vec<(u32, bool)>> = Mutex::new(Vec::new());

fn is_spotify(pid: u32) -> bool {
    let mut k = KNOWN.lock().unwrap();
    if let Some(e) = k.iter().find(|e| e.0 == pid) {
        return e.1;
    }
    if k.len() > 64 {
        k.clear();
    }
    let mut r = false;
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 520];
            let mut n = buf.len() as u32;
            if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok() {
                let p = String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
                r = p.ends_with("\\spotify.exe");
            }
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
    k.push((pid, r));
    r
}

fn vol_walk(set: f32) -> f32 {
    unsafe {
        let run = || -> windows::core::Result<f32> {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
            let se = mgr.GetSessionEnumerator()?;
            let mut result = -1f32;
            for i in 0..se.GetCount()? {
                let c = se.GetSession(i)?;
                let c2: IAudioSessionControl2 = c.cast()?;
                let pid = c2.GetProcessId()?;
                if pid == 0 || !is_spotify(pid) {
                    continue;
                }
                let v: ISimpleAudioVolume = c.cast()?;
                if set >= 0.0 {
                    v.SetMasterVolume(set, &windows::core::GUID::zeroed())?;
                }
                let lv = v.GetMasterVolume()?;
                if result < 0.0 {
                    result = lv;
                }
            }
            Ok(result)
        };
        run().unwrap_or(-1.0)
    }
}

pub fn spotify_pid() -> Option<u32> {
    unsafe {
        let run = || -> windows::core::Result<Option<u32>> {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dev = en.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let mgr: IAudioSessionManager2 = dev.Activate(CLSCTX_ALL, None)?;
            let se = mgr.GetSessionEnumerator()?;
            for i in 0..se.GetCount()? {
                let c2: IAudioSessionControl2 = se.GetSession(i)?.cast()?;
                let pid = c2.GetProcessId()?;
                if pid != 0 && is_spotify(pid) {
                    return Ok(Some(pid));
                }
            }
            Ok(None)
        };
        run().ok().flatten()
    }
}

pub fn vol_get() -> f32 {
    if !DEMO.load(Relaxed) {
        return vol_walk(-1.0);
    }
    f32::from_bits(DEMO_VOL.load(Relaxed))
}

pub fn vol_set(v: f32) {
    VOL_PENDING.store(v.to_bits(), SeqCst);
    if VOL_BUSY.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        loop {
            let p = VOL_PENDING.swap(u32::MAX, SeqCst);
            if p == u32::MAX {
                VOL_BUSY.store(false, SeqCst);
                return;
            }
            let v = f32::from_bits(p);
            if DEMO.load(Relaxed) {
                DEMO_VOL.store(v.to_bits(), Relaxed);
            } else {
                vol_walk(v);
            }
        }
    });
}

