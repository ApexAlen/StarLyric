use rustfft::{num_complex::Complex, FftPlanner};
use std::{
    sync::{
        atomic::{AtomicU64, AtomicUsize, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
        Mutex,
    },
    thread::sleep,
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, Result, RuntimeType},
    Foundation::{EventRegistrationToken, TypedEventHandler},
    Media::Control::*,
    Win32::{
        Media::Audio::*,
        System::{Com::*, WinRT::*},
    },
};
pub static LEVEL: Mutex<[f32; 96]> = Mutex::new([0.; 96]);
type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// 当前 SMTC 会话的快照。`anchor` 是 `anchor_at` 时刻的播放位置，
/// 之后的位置由本地时钟按播放倍率推进，不再依赖系统时间戳的精度。
#[derive(Clone)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub rate: f64,
    pub duration: f64,
    pub app: String,
    pub id: u64,
    anchor: f64,
    anchor_at: Instant,
    timeline: Option<(i64, i64, i64)>,
}
impl Track {
    fn advance(&self, now: Instant) -> f64 {
        let elapsed = now.saturating_duration_since(self.anchor_at).as_secs_f64();
        let pos = self.anchor + if self.playing { elapsed * self.rate } else { 0. };
        if self.duration > 0. {
            pos.min(self.duration)
        } else {
            pos
        }
    }
    pub fn position_at(&self, now: Instant) -> f64 {
        self.advance(now).max(0.)
    }
}
pub static TRACK: Mutex<Option<Track>> = Mutex::new(None);
fn now_ticks() -> i64 {
    let d = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    d.as_secs() as i64 * 10_000_000 + d.subsec_nanos() as i64 / 100 + 116_444_736_000_000_000
}
fn wake<S: RuntimeType + 'static, A: RuntimeType + 'static>(tx: &Sender<()>) -> TypedEventHandler<S, A> {
    let tx = tx.clone();
    TypedEventHandler::new(move |_, _| {
        let _ = tx.send(());
        Ok(())
    })
}
struct Watch {
    ptr: usize,
    app: String,
    session: Session,
    _tokens: Vec<EventRegistrationToken>,
}
/// 给每个 SMTC 会话挂上属性/播放/进度事件，事件到来立即唤醒监听线程。
fn watch(m: &Manager, watches: &mut Vec<Watch>, tx: &Sender<()>) {
    let Ok(list) = m.GetSessions() else { return };
    let Ok(size) = list.Size() else { return };
    let mut live: Vec<Session> = vec![];
    for i in 0..size {
        if let Ok(s) = list.GetAt(i) {
            live.push(s);
        }
    }
    let raw = |s: &Session| s.as_raw() as usize;
    watches.retain(|w| live.iter().any(|s| raw(s) == w.ptr));
    for s in live {
        let ptr = raw(&s);
        if watches.iter().any(|w| w.ptr == ptr) {
            continue;
        }
        let app = s.SourceAppUserModelId().map(|v| v.to_string()).unwrap_or_default();
        let mut tokens = vec![];
        if let Ok(t) = s.MediaPropertiesChanged(&wake::<Session, MediaPropertiesChangedEventArgs>(tx)) {
            tokens.push(t);
        }
        if let Ok(t) = s.PlaybackInfoChanged(&wake::<Session, PlaybackInfoChangedEventArgs>(tx)) {
            tokens.push(t);
        }
        if let Ok(t) = s.TimelinePropertiesChanged(&wake::<Session, TimelinePropertiesChangedEventArgs>(tx)) {
            tokens.push(t);
        }
        watches.push(Watch { ptr, app, session: s, _tokens: tokens });
    }
}
fn is_playing(w: &Watch) -> bool {
    w.session.GetPlaybackInfo().ok().and_then(|p| p.PlaybackStatus().ok())
        == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
}
const APP_KEYS: [&str; 6] = [
    "",
    "cloudmusic|netease|网易云",
    "qqmusic|qq音乐",
    "soda|qishui|汽水",
    "kuwo|kwmusic|酷我",
    "kugou|酷狗",
];
/// 在用户选定的来源里挑会话：优先 Windows 当前会话，其次是正在播放的，
/// 再次是任意可用会话（暂停时也能显示歌词）。
fn choose(m: &Manager, watches: &[Watch]) -> Option<Session> {
    let id = SOURCE.load(Ordering::Relaxed);
    let needle = APP_KEYS.get(id).copied().unwrap_or("");
    let allowed: Vec<&Watch> = watches
        .iter()
        .filter(|w| {
            let app = w.app.to_lowercase();
            needle.is_empty() || needle.split('|').any(|k| app.contains(k))
        })
        .collect();
    if allowed.is_empty() {
        return None;
    }
    let current = m.GetCurrentSession().ok();
    let cur_ptr = current.as_ref().map(|s| s.as_raw() as usize);
    let cur_app = current
        .as_ref()
        .and_then(|s| s.SourceAppUserModelId().ok())
        .map(|h| h.to_string());
    // 同一播放器可能同时存在多个 SMTC 会话（多个窗口/实例），优先按对象身份匹配。
    let cur_watch = cur_ptr
        .and_then(|p| allowed.iter().find(|w| w.ptr == p))
        .or_else(|| {
            cur_app
                .as_ref()
                .and_then(|a| allowed.iter().find(|w| &w.app == a))
        });
    if let Some(w) = cur_watch {
        if is_playing(w) {
            return Some(w.session.clone());
        }
    }
    if let Some(w) = allowed.iter().find(|w| is_playing(w)) {
        return Some(w.session.clone());
    }
    if let Some(w) = cur_watch {
        return Some(w.session.clone());
    }
    Some(allowed[0].session.clone())
}
fn update(m: &Manager, watches: &[Watch]) {
    let Some(session) = choose(m, watches) else {
        *TRACK.lock().unwrap() = None;
        return;
    };
    let app = session.SourceAppUserModelId().map(|v| v.to_string()).unwrap_or_default();
    let playback = session.GetPlaybackInfo().ok();
    let playing = playback.as_ref().and_then(|p| p.PlaybackStatus().ok())
        == Some(GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
    let rate = playback
        .as_ref()
        .and_then(|p| p.PlaybackRate().ok())
        .and_then(|r| r.Value().ok())
        .filter(|r| r.is_finite() && (0.05..=8.0).contains(r))
        .unwrap_or(1.0);
    let Ok(op) = session.TryGetMediaPropertiesAsync() else {
        return;
    };
    let Ok(props) = crate::wait_async(op, 1500) else {
        // 瞬时失败（换曲/切歌时很常见）：保留当前曲目，避免界面闪回占位。
        return;
    };
    let title = props.Title().map(|v| v.to_string()).unwrap_or_default().trim().to_owned();
    let artist = props.Artist().map(|v| v.to_string()).unwrap_or_default().trim().to_owned();
    if title.is_empty() {
        *TRACK.lock().unwrap() = None;
        return;
    }
    let timeline = session.GetTimelineProperties().ok();
    let sig = timeline.as_ref().and_then(|t| {
        Some((
            t.Position().ok()?.Duration,
            t.EndTime().ok()?.Duration,
            t.LastUpdatedTime().ok()?.UniversalTime,
        ))
    });
    let duration = sig.map(|(_, end, _)| end.max(0) as f64 / 1e7).unwrap_or(0.);
    let now = Instant::now();
    let mut guard = TRACK.lock().unwrap();
    let prev = guard.clone();
    // 把播放器上报的位置对齐到本机时钟；只有播放器刚更新过时间戳时才补偿网络/调度延迟。
    let fresh = |reported: f64| -> f64 {
        let dt = sig.map(|(_, _, stamp)| now_ticks() - stamp).unwrap_or(i64::MAX);
        // 只补偿 2 秒内的新鲜时间戳；播放器时间戳停更（异常/暂停）时不把进度推飞。
        let extra = if playing && (0..=20_000_000i64).contains(&dt) {
            (dt as f64 / 1e7) * rate
        } else {
            0.
        };
        (reported + extra).max(0.)
    };
    match prev {
        Some(p) if p.title == title && p.artist == artist && p.app == app => {
            let advanced = p.advance(now);
            let changed = sig.is_some() && sig != p.timeline;
            let anchor = if changed {
                fresh(sig.map(|(pos, _, _)| pos as f64 / 1e7).unwrap_or(0.))
            } else {
                advanced
            };
            guard.replace(Track {
                title,
                artist,
                playing,
                rate,
                duration: if duration > 0. { duration } else { p.duration },
                app,
                id: p.id,
                anchor,
                anchor_at: now,
                timeline: sig.or(p.timeline),
            });
        }
        _ => {
            let anchor = fresh(sig.map(|(pos, _, _)| pos as f64 / 1e7).unwrap_or(0.));
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed) + 1;
            guard.replace(Track {
                title,
                artist,
                playing,
                rate,
                duration,
                app,
                id,
                anchor,
                anchor_at: now,
                timeline: sig,
            });
        }
    }
}
pub fn start() {
    std::thread::spawn(|| unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        loop {
            let (tx, rx) = mpsc::channel::<()>();
            let manager = loop {
                match GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
                    .ok()
                    .and_then(|op| crate::wait_async(op, 2000).ok())
                {
                    Some(m) => break m,
                    None => {
                        *TRACK.lock().unwrap() = None;
                        sleep(Duration::from_millis(500));
                    }
                }
            };
            let _ = manager.CurrentSessionChanged(&wake::<Manager, CurrentSessionChangedEventArgs>(&tx));
            let _ = manager.SessionsChanged(&wake::<Manager, SessionsChangedEventArgs>(&tx));
            let mut watches: Vec<Watch> = vec![];
            loop {
                if manager.GetSessions().is_err() {
                    // SMTC 服务本身不可用：断开连接；会话被播放器关闭由 watch() 正常处理。
                    *TRACK.lock().unwrap() = None;
                    break;
                }
                watch(&manager, &mut watches, &tx);
                update(&manager, &watches);
                match rx.recv_timeout(Duration::from_millis(150)) {
                    Ok(()) | Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                while rx.try_recv().is_ok() {}
            }
            sleep(Duration::from_millis(500));
        }
    });
    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        loop {
            let _ = capture(false);
            *LEVEL.lock().unwrap() = [0.; 96];
            sleep(Duration::from_secs(2))
        }
    });
}
unsafe fn capture(mic: bool) -> Result<()> {
    let flow = if mic { eCapture } else { eRender };
    let target = if mic { &VOICE } else { &LEVEL };
    if mic && !enabled() {
        return Ok(());
    }
    let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let dev = e.GetDefaultAudioEndpoint(flow, eConsole)?;
    let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
    let fmt = client.GetMixFormat()?;
    let ch = (*fmt).nChannels as usize;
    let rate = (*fmt).nSamplesPerSec as f32;
    let bits = (*fmt).wBitsPerSample;
    let init = client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        if mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK },
        1000000,
        0,
        fmt,
        None,
    );
    CoTaskMemFree(Some(fmt.cast()));
    init?;
    if ch == 0 || !matches!(bits, 16 | 32) {
        return Ok(());
    }
    let c: IAudioCaptureClient = client.GetService()?;
    if mic && !enabled() {
        return Ok(());
    }
    client.Start()?;
    if mic {
        STATE.store(2, Ordering::SeqCst)
    }
    let mut fft = FftPlanner::<f32>::new();
    let fft = fft.plan_fft_forward(2048);
    let mut ring = [0f32; 2048];
    let mut at = 0;
    let mut data = [Complex::new(0., 0.); 2048];
    let mut last = Instant::now();
    let mut check = Instant::now();
    loop {
        sleep(Duration::from_millis(12));
        if mic && !enabled() {
            client.Stop()?;
            return Ok(());
        }
        if check.elapsed().as_secs() > 2 {
            let a = dev.GetId()?;
            let b = e.GetDefaultAudioEndpoint(flow, eConsole)?.GetId()?;
            let changed = a.as_wide() != b.as_wide();
            CoTaskMemFree(Some(a.0.cast()));
            CoTaskMemFree(Some(b.0.cast()));
            if changed {
                return Ok(());
            }
            check = Instant::now();
        }
        while c.GetNextPacketSize()? > 0 {
            let (mut ptr, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            c.GetBuffer(&mut ptr, &mut frames, &mut flags, None, None)?;
            for i in 0..frames as usize {
                let mut v = 0.;
                if flags & 2 == 0 && !ptr.is_null() {
                    for j in 0..ch.min(2) {
                        let p = i * ch + j;
                        v += if bits == 32 {
                            *ptr.cast::<f32>().add(p)
                        } else {
                            *ptr.cast::<i16>().add(p) as f32 / 32768.
                        };
                    }
                }
                ring[at] = v / ch.min(2) as f32;
                at = (at + 1) % 2048;
            }
            c.ReleaseBuffer(frames)?;
            last = Instant::now();
        }
        if last.elapsed().as_millis() > 100 {
            *target.lock().unwrap() = [0.; 96];
            continue;
        }
        for i in 0..2048 {
            data[i] = Complex::new(
                ring[(at + i) % 2048]
                    * (0.5 - 0.5 * (i as f32 * std::f32::consts::TAU / 2048.).cos()),
                0.,
            );
        }
        fft.process(&mut data);
        let mut out = target.lock().unwrap();
        for i in 0..96 {
            let bin =
                |x: f32| ((45. * 350f32.powf(x / 96.) * 2048. / rate) as usize).clamp(1, 1022);
            let l = bin(i as f32);
            let h = bin(i as f32 + 1.).max(l + 1);
            let peak = data[l..h].iter().map(|z| z.norm()).fold(0f32, f32::max);
            let peak = if mic {
                (peak - 0.32).max(0.) * 3.5
            } else {
                peak
            };
            out[i] = ((peak * (1. + i as f32 / 30.)).ln_1p() / 5.).min(1.);
        }
    }
}
pub static SOURCE: AtomicUsize = AtomicUsize::new(0);
pub const SOURCES: [&str; 6] = [
    "自动",
    "网易云音乐",
    "QQ 音乐",
    "汽水音乐",
    "酷我音乐",
    "酷狗音乐",
];

static VOICE: Mutex<[f32; 96]> = Mutex::new([0.; 96]);
static STATE: AtomicUsize = AtomicUsize::new(0);
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn enabled() -> bool {
    ON.load(Ordering::SeqCst)
}
#[test]
#[ignore]
fn live_smtc_tracks_position() {
    start();
    std::thread::sleep(Duration::from_millis(1500));
    let a = TRACK.lock().unwrap().clone().expect("active SMTC session");
    let t0 = Instant::now();
    std::thread::sleep(Duration::from_millis(1400));
    let b = TRACK.lock().unwrap().clone().expect("active SMTC session");
    eprintln!(
        "SMTC: {} - {} app={} playing={} pos_a={:.2} pos_b={:.2}",
        a.title,
        a.artist,
        a.app,
        a.playing,
        a.position_at(t0),
        b.position_at(Instant::now())
    );
    assert!(!a.title.is_empty());
    if a.playing && a.title == b.title {
        assert!(b.position_at(Instant::now()) > a.position_at(t0) + 1.0);
    }
}
pub fn toggle() {
    if ON.swap(!enabled(), Ordering::SeqCst) {
        *VOICE.lock().unwrap() = [0.; 96];
        return;
    }
    STATE.store(1, Ordering::SeqCst);
    static WORKER: std::sync::Once = std::sync::Once::new();
    WORKER.call_once(|| {
        std::thread::spawn(|| unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            loop {
                if !enabled() {
                    sleep(Duration::from_millis(50));
                    continue;
                }
                STATE.store(1, Ordering::SeqCst);
                let failed = capture(true).is_err();
                *VOICE.lock().unwrap() = [0.; 96];
                if enabled() && failed {
                    STATE.store(3, Ordering::SeqCst);
                    ON.store(false, Ordering::SeqCst);
                }
                sleep(Duration::from_millis(100));
            }
        });
    });
}
pub fn mic_label() -> &'static str {
    match (enabled(), STATE.load(Ordering::SeqCst)) {
        (true, 2) => "麦克风律动   ·   已开启",
        (true, _) => "麦克风律动   ·   连接中",
        (false, 3) => "麦克风不可用  ·  重试",
        _ => "麦克风律动   ·   已关闭",
    }
}
pub fn mix(music: &mut [f32; 96]) {
    if !enabled() {
        return;
    }
    let voice = VOICE.lock().unwrap();
    let energy = voice.iter().copied().fold(0f32, f32::max);
    for (i, v) in music.iter_mut().enumerate() {
        *v = v.max((voice[i] * 0.85 + energy * 0.28).min(1.))
    }
}
#[test]
fn position_is_clamped_to_duration() {
    let now = Instant::now();
    let t = Track {
        title: "t".into(),
        artist: "a".into(),
        playing: true,
        rate: 1.0,
        duration: 10.0,
        app: "app".into(),
        id: 1,
        anchor: 9.0,
        anchor_at: now - Duration::from_secs(5),
        timeline: None,
    };
    assert!((t.position_at(now) - 10.0).abs() < 0.001);
    let idle = Track {
        playing: false,
        duration: 0.0,
        ..t
    };
    assert!((idle.position_at(now) - 9.0).abs() < 0.001);
}
#[test]
fn disabled_mic_is_silent() {
    let mut levels = [0.15; 96];
    *VOICE.lock().unwrap() = [0.8; 96];
    mix(&mut levels);
    assert_eq!(levels, [0.15; 96]);
    ON.store(true, Ordering::SeqCst);
    mix(&mut levels);
    assert!(levels[40] > 0.8);
    toggle();
    assert!(!enabled());
    assert_eq!(*VOICE.lock().unwrap(), [0.; 96]);
}
