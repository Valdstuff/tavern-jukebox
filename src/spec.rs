use crate::media::{self, Ev};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU8, Ordering::*};
use std::sync::Once;
use std::time::Duration;
use windows::core::{Interface, GUID, HRESULT, IUnknown};
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VT_BLOB;

pub const BARS: usize = 16;
const N: usize = 1024;
const RATE: u32 = 44100;
const FRAME_MS: u64 = 40;

pub static LEVELS: [AtomicU8; BARS] = [const { AtomicU8::new(0) }; BARS];
pub static WAVE: [AtomicU8; 64] = [const { AtomicU8::new(128) }; 64];
pub static STATE: AtomicI32 = AtomicI32::new(0);
static WANT: AtomicBool = AtomicBool::new(false);
static WAKE: Ev = Ev::new();
static START: Once = Once::new();

pub fn set_wanted(on: bool) {
    if WANT.swap(on, SeqCst) == on {
        return;
    }
    if on {
        START.call_once(|| {
            std::thread::spawn(run);
        });
        WAKE.set();
    } else {
        WAKE.reset();
    }
}

#[repr(C)]
struct HVtbl {
    qi: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add: unsafe extern "system" fn(*mut c_void) -> u32,
    rel: unsafe extern "system" fn(*mut c_void) -> u32,
    done: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
}

#[repr(C)]
struct Handler(*const HVtbl);
unsafe impl Sync for Handler {}

static DONE_EV: AtomicIsize = AtomicIsize::new(0);
static VT: HVtbl = HVtbl { qi: h_qi, add: h_ref, rel: h_ref, done: h_done };
static HANDLER: Handler = Handler(&VT);

unsafe extern "system" fn h_qi(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
    if *iid == IUnknown::IID || *iid == IAgileObject::IID || *iid == IActivateAudioInterfaceCompletionHandler::IID {
        *out = this;
        HRESULT(0)
    } else {
        *out = std::ptr::null_mut();
        E_NOINTERFACE
    }
}

unsafe extern "system" fn h_ref(_: *mut c_void) -> u32 {
    1
}

unsafe extern "system" fn h_done(_: *mut c_void, _: *mut c_void) -> HRESULT {
    let _ = SetEvent(HANDLE(DONE_EV.load(SeqCst) as *mut _));
    HRESULT(0)
}

struct Cap {
    ac: IAudioClient,
    cc: IAudioCaptureClient,
}

impl Drop for Cap {
    fn drop(&mut self) {
        unsafe {
            let _ = self.ac.Stop();
        }
    }
}

fn open(pid: u32) -> windows::core::Result<Cap> {
    unsafe {
        let mut p = AUDIOCLIENT_ACTIVATION_PARAMS::default();
        p.ActivationType = AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK;
        p.Anonymous.ProcessLoopbackParams = AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS { TargetProcessId: pid, ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE };
        let mut pv = std::mem::ManuallyDrop::new(PROPVARIANT::default());
        let v = &mut *pv.Anonymous.Anonymous;
        v.vt = VT_BLOB;
        v.Anonymous.blob = BLOB { cbSize: std::mem::size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32, pBlobData: &mut p as *mut _ as *mut u8 };
        let ev = CreateEventW(None, false, false, None)?;
        DONE_EV.store(ev.0 as isize, SeqCst);
        let raw = &HANDLER as *const Handler as *mut c_void;
        let h = IActivateAudioInterfaceCompletionHandler::from_raw_borrowed(&raw).unwrap();
        let op = ActivateAudioInterfaceAsync(VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, &IAudioClient::IID, Some(&*pv), h);
        let op = match op {
            Ok(o) => o,
            Err(e) => {
                let _ = CloseHandle(ev);
                return Err(e);
            }
        };
        WaitForSingleObject(ev, 5000);
        let _ = CloseHandle(ev);
        let mut hr = windows::core::HRESULT(0);
        let mut unk = None;
        op.GetActivateResult(&mut hr, &mut unk)?;
        hr.ok()?;
        let ac: IAudioClient = unk.ok_or_else(windows::core::Error::empty)?.cast()?;
        let fmt = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        ac.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 2_000_000, 0, &fmt, None)?;
        let cc: IAudioCaptureClient = ac.GetService()?;
        ac.Start()?;
        Ok(Cap { ac, cc })
    }
}

fn drain(c: &Cap, ring: &mut Vec<f32>) -> windows::core::Result<bool> {
    let mut got = false;
    unsafe {
        while c.cc.GetNextPacketSize()? > 0 {
            let (mut d, mut n, mut f) = (std::ptr::null_mut(), 0u32, 0u32);
            c.cc.GetBuffer(&mut d, &mut n, &mut f, None, None)?;
            if f & 2 != 0 {
                ring.extend(std::iter::repeat(0.0).take(n as usize));
            } else {
                let s = std::slice::from_raw_parts(d as *const i16, n as usize * 2);
                ring.extend(s.chunks_exact(2).map(|p| (p[0] as f32 + p[1] as f32) / 65536.0));
            }
            c.cc.ReleaseBuffer(n)?;
            got = true;
        }
    }
    Ok(got)
}

fn fft(re: &mut [f32; N], im: &mut [f32; N]) {
    let mut j = 0;
    for i in 1..N {
        let mut bit = N >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= N {
        let a = -2.0 * std::f32::consts::PI / len as f32;
        let (wr, wi) = (a.cos(), a.sin());
        for s in (0..N).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (u, v) = (s + k, s + k + len / 2);
                let (tr, ti) = (re[v] * cr - im[v] * ci, re[v] * ci + im[v] * cr);
                re[v] = re[u] - tr;
                im[v] = im[u] - ti;
                re[u] += tr;
                im[u] += ti;
                (cr, ci) = (cr * wr - ci * wi, cr * wi + ci * wr);
            }
        }
        len <<= 1;
    }
}

struct Analyzer {
    re: [f32; N],
    im: [f32; N],
    win: [f32; N],
    edges: [usize; BARS + 1],
    gain: f32,
    wg: f32,
}

impl Analyzer {
    fn new() -> Analyzer {
        let mut win = [0f32; N];
        for (i, w) in win.iter_mut().enumerate() {
            *w = 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N as f32).cos();
        }
        let mut edges = [0usize; BARS + 1];
        for (i, e) in edges.iter_mut().enumerate() {
            let f = 50.0 * (14000.0f32 / 50.0).powf(i as f32 / BARS as f32);
            *e = ((f * N as f32 / RATE as f32) as usize).max(i + 1).min(N / 2);
        }
        Analyzer { re: [0.0; N], im: [0.0; N], win, edges, gain: 0.0, wg: 0.0 }
    }

    fn run(&mut self, x: &[f32]) {
        let mut w = [0f32; 64];
        for (k, v) in w.iter_mut().enumerate() {
            *v = x[k * 16..k * 16 + 16].iter().sum::<f32>() / 16.0;
        }
        let peak = w.iter().fold(0f32, |m, v| m.max(v.abs()));
        self.wg = peak.max(self.wg * 0.99);
        for k in 0..64 {
            WAVE[k].store(((w[k] / self.wg.max(0.02)).clamp(-1.0, 1.0) * 127.0 + 128.0) as u8, Relaxed);
        }
        for i in 0..N {
            self.re[i] = x[i] * self.win[i];
            self.im[i] = 0.0;
        }
        let rms = (x.iter().map(|v| v * v).sum::<f32>() / N as f32).sqrt();
        if rms < 0.0003 {
            self.gain *= 0.9;
            for l in &LEVELS {
                l.store(0, Relaxed);
            }
            return;
        }
        fft(&mut self.re, &mut self.im);
        let mut mag = [0f32; BARS];
        for b in 0..BARS {
            let (lo, hi) = (self.edges[b], self.edges[b + 1].max(self.edges[b] + 1));
            let p: f32 = (lo..hi).map(|k| self.re[k] * self.re[k] + self.im[k] * self.im[k]).sum::<f32>() / (hi - lo) as f32;
            mag[b] = p.sqrt() / N as f32 * (1.0 + b as f32 * 0.35);
        }
        let top = mag.iter().cloned().fold(0.0, f32::max);
        self.gain = top.max(self.gain * 0.985);
        for b in 0..BARS {
            let db = 20.0 * (mag[b] / self.gain.max(1e-9)).max(1e-6).log10();
            LEVELS[b].store((((db + 40.0) / 40.0).clamp(0.0, 1.0) * 255.0) as u8, Relaxed);
        }
    }
}

fn demo(t: f32, ring: &mut Vec<f32>) {
    let n = (RATE as u64 * FRAME_MS / 1000) as usize;
    for i in 0..n {
        let x = t + i as f32 / RATE as f32;
        let beat = ((x * 2.0).fract() < 0.15) as i32 as f32;
        let v = 0.25 * (x * 110.0 * 6.283).sin() * (0.4 + 0.6 * beat)
            + 0.12 * (x * (440.0 + 200.0 * (x * 0.7).sin()) * 6.283).sin()
            + 0.08 * (x * 2200.0 * 6.283).sin() * (x * 3.1).sin().abs()
            + 0.05 * (x * 7000.0 * 6.283).sin() * beat;
        ring.push(v);
    }
}

fn run() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut a = Analyzer::new();
    loop {
        WAKE.wait_manual();
        let mut ring: Vec<f32> = vec![0.0; N];
        let mut t = 0.0f32;
        let mut cap: Option<Cap> = None;
        let mut retry = 0u32;
        while WANT.load(SeqCst) {
            if media::DEMO.load(Relaxed) {
                STATE.store(1, SeqCst);
                demo(t, &mut ring);
                t += FRAME_MS as f32 / 1000.0;
            } else {
                if cap.is_none() {
                    if retry > 0 {
                        retry -= 1;
                    } else {
                        let pid = media::spotify_pid();
                        let res = pid.map(open);
                        match res {
                            Some(Ok(c)) => {
                                cap = Some(c);
                                STATE.store(1, SeqCst);
                            }
                            Some(Err(_)) => {
                                STATE.store(-1, SeqCst);
                                retry = 60;
                            }
                            None => retry = 25,
                        }
                    }
                }
                let got = match &cap {
                    Some(c) => match drain(c, &mut ring) {
                        Ok(g) => g,
                        Err(_) => {
                            cap = None;
                            retry = 25;
                            false
                        }
                    },
                    None => false,
                };
                if !got {
                    ring.extend(std::iter::repeat(0.0).take((RATE as u64 * FRAME_MS / 1000) as usize));
                }
            }
            if ring.len() > N {
                ring.drain(..ring.len() - N);
            }
            a.run(&ring);
            std::thread::sleep(Duration::from_millis(FRAME_MS));
        }
        drop(cap);
        for l in &LEVELS {
            l.store(0, Relaxed);
        }
    }
}
