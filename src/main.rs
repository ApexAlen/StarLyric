#![windows_subsystem = "windows"]
mod edition;
mod fonts;
mod media;
mod online;
mod qq;
mod startup;
mod typeface;
mod ui;
use std::{
    fs,
    mem::*,
    path::PathBuf,
    ptr::*,
    sync::atomic::{AtomicI32, Ordering},
    time::*,
};
use windows::{
    core::{Error, RuntimeType, HRESULT},
    Foundation::{AsyncStatus, IAsyncOperation, IAsyncOperationWithProgress},
};
use windows_sys::Win32::{
    Foundation::*,
    Globalization::MultiByteToWideChar,
    Graphics::Gdi::*,
    System::LibraryLoader::*,
    UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*},
};
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn home() -> PathBuf {
    if let Some(p) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(p).join("StarLyric");
    }
    if let Some(p) = std::env::var_os("USERPROFILE") {
        return PathBuf::from(p)
            .join("AppData")
            .join("Local")
            .join("StarLyric");
    }
    std::env::temp_dir().join("StarLyric")
}
/// 等待 WinRT 异步操作完成；超时后取消，避免播放器或网络卡住时后台线程永久阻塞。
pub fn wait_async<T: RuntimeType + 'static>(
    op: IAsyncOperation<T>,
    timeout_ms: u64,
) -> windows::core::Result<T> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let status = op.Status()?;
        if status == AsyncStatus::Completed {
            return op.GetResults();
        }
        if status == AsyncStatus::Canceled {
            return Err(Error::from(HRESULT(0x800704C7u32 as i32)));
        }
        if status == AsyncStatus::Error {
            return Err(Error::from(
                op.ErrorCode().unwrap_or(HRESULT(0x80004005u32 as i32)),
            ));
        }
        if Instant::now() >= deadline {
            let _ = op.Cancel();
            return Err(Error::from(HRESULT(0x800705B4u32 as i32)));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
pub fn wait_async_progress<T: RuntimeType + 'static, P: RuntimeType + 'static>(
    op: IAsyncOperationWithProgress<T, P>,
    timeout_ms: u64,
) -> windows::core::Result<T> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    loop {
        let status = op.Status()?;
        if status == AsyncStatus::Completed {
            return op.GetResults();
        }
        if status == AsyncStatus::Canceled {
            return Err(Error::from(HRESULT(0x800704C7u32 as i32)));
        }
        if status == AsyncStatus::Error {
            return Err(Error::from(
                op.ErrorCode().unwrap_or(HRESULT(0x80004005u32 as i32)),
            ));
        }
        if Instant::now() >= deadline {
            let _ = op.Cancel();
            return Err(Error::from(HRESULT(0x800705B4u32 as i32)));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
/// 带超时的 WinRT HTTP GET，避免网络卡住时歌词查询线程长期滞留。
pub fn http_get(
    client: &windows::Web::Http::HttpClient,
    url: &str,
    timeout_ms: u64,
) -> windows::core::Result<String> {
    let uri = windows::Foundation::Uri::CreateUri(&url.into())?;
    let op = client.GetStringAsync(&uri)?;
    Ok(wait_async_progress(op, timeout_ms)?.to_string())
}
static CMD: AtomicI32 = AtomicI32::new(0);
unsafe extern "system" fn proc(h: HWND, m: u32, a: usize, b: isize) -> isize {
    match m {
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            ui::panel(dc);
            EndPaint(h, &ps);
        }
        WM_DRAWITEM => {
            ui::item(b as *const _);
            return 1;
        }
        WM_COMMAND => {
            if b != 0 && GetDlgItem(h, (a & 65535) as i32) == b as HWND {
                CMD.store((a & 65535) as i32, Ordering::Relaxed)
            }
        }
        WM_CLOSE => {
            ShowWindow(h, SW_HIDE);
        }
        WM_APP if b == WM_RBUTTONUP as isize => match popup(h, None) {
            14 => CMD.store(14, Ordering::Relaxed),
            1 => {
                ShowWindow(h, SW_RESTORE);
                SetForegroundWindow(h);
            }
            _ => {}
        },
        WM_APP if b == WM_LBUTTONUP as isize => {
            ShowWindow(h, SW_RESTORE);
            SetForegroundWindow(h);
        }
        _ => return DefWindowProcW(h, m, a, b),
    }
    0
}
fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
/// [mm:ss.xx]、[mm:ss:xx] 以及逐字标签 <mm:ss.xx> 的合法性检查。
fn parse_stamp(m: &str, s: &str) -> Option<f64> {
    let mins = m.parse::<u32>().ok()?;
    let sec = if let Some((a, frac)) = s.split_once(':') {
        let whole = a.parse::<u32>().ok()?;
        let frac_value = frac.parse::<u32>().ok()?;
        if frac.is_empty() {
            return None;
        }
        whole as f64 + frac_value as f64 / 10f64.powi(frac.len() as i32)
    } else {
        let v = s.parse::<f64>().ok()?;
        if v.is_finite() { v } else { return None; }
    };
    Some(mins as f64 * 60. + sec)
}
fn is_word_tag(inner: &str) -> bool {
    let mut parts = inner.splitn(3, ':');
    let (Some(m), Some(rest)) = (parts.next(), parts.next()) else {
        return false;
    };
    if !digits(m) {
        return false;
    }
    match parts.next() {
        Some(frac) => digits(rest) && digits(frac),
        None => {
            let mut sub = rest.splitn(2, '.');
            let (Some(sec), frac) = (sub.next(), sub.next()) else {
                return false;
            };
            digits(sec) && frac.map_or(true, digits)
        }
    }
}
fn strip_word_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('<') {
        out.push_str(&rest[..p]);
        let tail = &rest[p..];
        if let Some(end) = tail.find('>') {
            if is_word_tag(&tail[1..end]) {
                rest = &tail[end + 1..];
                continue;
            }
        }
        out.push('<');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out
}
fn lrc(s: &str) -> Vec<(f64, String)> {
    let mut v = vec![];
    let mut offset = 0.;
    for line in s.lines() {
        let plain = line.trim_start_matches('\u{feff}').trim().to_owned();
        let mut l = plain.as_str();
        let mut stamps = vec![];
        while let Some((tag, txt)) = l.strip_prefix('[').and_then(|x| x.split_once(']')) {
            l = txt;
            if let Some((m, s)) = tag.split_once(':') {
                if m == "offset" {
                    offset = s.parse::<f64>().unwrap_or(0.) / 1000.;
                }
                if let Some(t) = parse_stamp(m, s) {
                    stamps.push(t)
                }
            }
        }
        if stamps.is_empty() && !l.is_empty() && l == plain && chinese(l) {
            if let Some((_, txt)) = v.last_mut() {
                let txt: &mut String = txt;
                if !txt.is_empty() && !chinese(txt) && !txt.contains('\n') {
                    txt.push('\n');
                    txt.push_str(l);
                }
            }
        }
        for t in stamps {
            v.push((t, strip_word_tags(l).trim().to_string()))
        }
    }
    for (t, _) in &mut v {
        *t -= offset
    }
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut rows: Vec<(f64, String)> = Vec::new();
    for (at, txt) in v {
        if let Some((prev, line)) = rows.last_mut() {
            if (at - *prev).abs() < 0.035 {
                if !txt.is_empty() && *line != txt {
                    if line.is_empty() {
                        *line = txt
                    } else if !line.contains('\n') {
                        if chinese(line) && !chinese(&txt) {
                            *line = format!("{txt}\n{line}")
                        } else {
                            line.push('\n');
                            line.push_str(&txt)
                        }
                    }
                }
                continue;
            }
        }
        rows.push((at, txt))
    }
    rows
}
fn chinese(s: &str) -> bool {
    s.chars().any(|x| matches!(x, '一'..='鿿'))
}
fn pair<'a>(line: &'a str, next: &'a str) -> (&'a str, &'a str) {
    for sep in ["\n", " // ", " | ", " / ", "　", "【", "（", "("] {
        if let Some((a, b)) = line.split_once(sep) {
            if sep == "\n" || (!chinese(a) && chinese(b) && !a.trim().is_empty()) {
                return (a.trim(), b.trim().trim_end_matches(['】', '）', ')']));
            }
        }
    }
    (line, next.lines().next().unwrap_or(""))
}
fn current(lines: &[(f64, String)], pos: f64) -> usize {
    lines.partition_point(|l| l.0 <= pos)
}
fn merge_translation(original: &mut [(f64, String)], translation: &[(f64, String)]) {
    for (t, s) in translation {
        let s = s.trim();
        if s.is_empty() || s == "//" || !chinese(s) {
            continue;
        }
        let Some((at, line)) = original
            .iter_mut()
            .min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs()))
        else {
            continue;
        };
        if (*at - t).abs() > 0.45 || line.is_empty() || line == s || !pair(line, "").1.is_empty() {
            continue;
        }
        line.push('\n');
        line.push_str(s);
    }
}
fn decode_utf16(bytes: &[u8], big: bool) -> String {
    let units: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| {
            if big {
                u16::from_be_bytes([c[0], c[1]])
            } else {
                u16::from_le_bytes([c[0], c[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}
fn looks_utf16(bytes: &[u8], big: bool) -> bool {
    if bytes.len() < 4 || bytes.len() % 2 != 0 {
        return false;
    }
    let total = (bytes.len() / 2) as usize;
    let mut zero_hi = 0usize;
    let mut zero_lo = 0usize;
    for c in bytes.chunks_exact(2) {
        let (lo, hi) = if big { (c[1], c[0]) } else { (c[0], c[1]) };
        if hi == 0 {
            zero_hi += 1;
        }
        if lo == 0 {
            zero_lo += 1;
        }
    }
    zero_hi * 3 > total * 2 && zero_lo * 3 < total
}
fn decode_ansi(bytes: &[u8], cp: u32) -> Option<String> {
    unsafe {
        let n = MultiByteToWideChar(cp, 0, bytes.as_ptr(), bytes.len() as i32, null_mut(), 0);
        if n <= 0 {
            return None;
        }
        let mut out = vec![0u16; n as usize];
        let got = MultiByteToWideChar(
            cp,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            out.as_mut_ptr(),
            n,
        );
        if got <= 0 {
            return None;
        }
        out.truncate(got as usize);
        Some(String::from_utf16_lossy(&out))
    }
}
/// 本地 LRC 常见编码：UTF-8(带/不带 BOM)、UTF-16 LE/BE、GB18030/GBK。
fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(&bytes[3..]).into_owned();
    }
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return decode_utf16(&bytes[2..], false);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return decode_utf16(&bytes[2..], true);
    }
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_owned();
    }
    if looks_utf16(bytes, false) {
        return decode_utf16(bytes, false);
    }
    if looks_utf16(bytes, true) {
        return decode_utf16(bytes, true);
    }
    for cp in [54936u32, 936u32] {
        if let Some(s) = decode_ansi(bytes, cp) {
            return s;
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
}
fn local(path: &std::path::Path) -> Vec<(f64, String)> {
    let mut rows = fs::read(path)
        .map(|b| lrc(&decode_text(&b)))
        .unwrap_or_default();
    if !rows.is_empty() {
        for ext in ["zh.lrc", "zh-CN.lrc", "trans.lrc", "tlyric.lrc"] {
            if let Ok(b) = fs::read(path.with_extension(ext)) {
                merge_translation(&mut rows, &lrc(&decode_text(&b)));
            }
        }
    }
    rows
}
fn lookup(title: &str, artist: &str) -> Vec<(f64, String)> {
    let dir = home().join("Lyrics");
    for name in [
        format!("{artist} - {title}"),
        format!("{title} - {artist}"),
        title.into(),
    ] {
        let safe: String = name
            .chars()
            .filter(|x| !r#"<>:"/\|?*"#.contains(*x))
            .collect();
        let rows = local(&dir.join(format!("{safe}.lrc")));
        if !rows.is_empty() {
            return rows;
        }
    }
    let name = online::key(&online::clean(title));
    let artist = online::key(artist);
    let candidates = [
        name.clone(),
        format!("{artist}{name}"),
        format!("{name}{artist}"),
    ];
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("lrc"))
            {
                continue;
            }
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            if candidates.contains(&online::key(&online::clean(&stem))) {
                let rows = local(&path);
                if !rows.is_empty() {
                    return rows;
                }
            }
        }
    }
    vec![]
}
struct Surface {
    dc: HDC,
    old: HGDIOBJ,
    bmp: HBITMAP,
    p: *mut u32,
    width: i32,
    height: i32,
    pitch: i32,
    scale: f32,
    masks: std::cell::RefCell<[typeface::Mask; 3]>,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteDC(self.dc);
            DeleteObject(self.bmp);
        }
    }
}
impl Surface {
    unsafe fn new(width: i32, screen_h: i32) -> Self {
        let scale = (screen_h as f32 / 1440.)
            .min(width as f32 / 1700.)
            .clamp(0.45, 3.);
        let height = (194. * scale).ceil() as i32;
        let dc = CreateCompatibleDC(null_mut());
        let mut bi: BITMAPINFO = zeroed();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: 40,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..zeroed()
        };
        let mut p = null_mut();
        let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut p, null_mut(), 0);
        assert!(!p.is_null());
        let old = SelectObject(dc, bmp);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0xffffff);
        SetTextAlign(dc, TA_CENTER);
        Self {
            dc,
            old,
            bmp,
            p: p.cast(),
            width,
            height,
            pitch: (8. * scale).round() as i32,
            scale,
            masks: Default::default(),
        }
    }
    unsafe fn text(&self, s: &str, y: f32, small: bool, age: f32, len: f32) {
        if s.is_empty() {
            return;
        }
        let mut masks = self.masks.borrow_mut();
        let mask = &mut masks[small as usize];
        mask.update(s, small, self.scale, self.width, 0);
        mask.draw(self, y, small, age, len);
    }
    unsafe fn frame(
        &self,
        h: HWND,
        x: i32,
        y: i32,
        now: f32,
        bands: &[f32; 96],
        line: &str,
        next: &str,
        age: f32,
        len: f32,
    ) {
        let (ww, hh, s) = (self.width, self.height, self.scale);
        write_bytes(self.p, 0, (ww * hh) as usize);
        let (main, translation) = pair(line, "");
        let (upcoming, _) = pair(next, "");
        if !translation.is_empty() {
            {
                let mut masks = self.masks.borrow_mut();
                masks[0].update(main, false, self.scale, self.width, 0);
                let size = (masks[0].ink() as f32 / self.scale * 0.94)
                    .round()
                    .clamp(18., 38.) as i32;
                masks[2].update(translation, true, self.scale, self.width, size);
                masks[0].draw(self, masks[0].anchor(self.scale, true), false, age, len);
                masks[2].draw(self, masks[2].anchor(self.scale, false), true, age, len);
            }
            self.text(upcoming, 151., true, age, len);
        } else {
            self.text(main, 104., false, age, len);
            self.text(upcoming, 154., true, age, len);
        }
        let pixels = std::slice::from_raw_parts_mut(self.p, (ww * hh) as usize);
        let step = self.pitch;
        let center = ww / 2;
        for i in 0..ww / step {
            let px = i * step + step / 2;
            let d = (px - center).abs() as f32 / center as f32;
            let v = bands[(d * 95.) as usize];
            let amp = (4.
                + v * (56. + 16. * (i as f32 * 12.1 + now * 2.).sin())
                    * (0.13 + 0.87 * (d * 3.3).min(1.)))
                * s;
            let color =
                0xff0000ff | (((85. + 151. * d) as u32) << 16) | (((238. - 89. * d) as u32) << 8);
            for j in hh - (amp as i32) - 2..hh - 1 {
                for k in px - step / 2..px + step / 2 {
                    let p = &mut pixels[(j * ww + k) as usize];
                    if *p == 0 {
                        *p = if (k - px).abs() <= (step - 1) / 4 {
                            color
                        } else {
                            0x22101b20
                        }
                    }
                }
            }
        }
        let blend = BLENDFUNCTION {
            BlendOp: 0,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: 1,
        };
        let success = UpdateLayeredWindow(
            h,
            null_mut(),
            &POINT { x, y },
            &SIZE { cx: ww, cy: hh },
            self.dc,
            &POINT { x: 0, y: 0 },
            0,
            &blend,
            ULW_ALPHA,
        );
        if std::env::args().any(|x| x == "--test") {
            assert_ne!(success, 0);
        }
    }
}
unsafe fn window(
    class: &str,
    title: &str,
    style: u32,
    ex: u32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    parent: HWND,
    id: i32,
) -> HWND {
    CreateWindowExW(
        ex,
        w(class).as_ptr(),
        w(title).as_ptr(),
        style,
        x,
        y,
        width,
        height,
        parent,
        id as HMENU,
        GetModuleHandleW(null()),
        null(),
    )
}
unsafe extern "system" fn monitor(h: HMONITOR, _: HDC, _: *mut RECT, p: isize) -> i32 {
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(h, &mut info) != 0 {
        let list = &mut *(p as *mut Vec<MONITORINFO>);
        if info.dwFlags == 1 {
            list.insert(0, info)
        } else {
            list.push(info)
        }
    }
    1
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let test = std::env::args().any(|x| x == "--test");
        let silent = std::env::args().any(|a| a == "--silent");
        let title = if test {
            "StarLyricTest04"
        } else {
            "星涟歌词 · 设置"
        };
        let existing = FindWindowW(w("StarLyricPanel").as_ptr(), null());
        if !test && !existing.is_null() {
            if silent {
                return;
            }
            ShowWindow(existing, SW_RESTORE);
            SetForegroundWindow(existing);
            return;
        }
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(proc);
        wc.hInstance = GetModuleHandleW(null());
        wc.hbrBackground = (COLOR_WINDOW + 1) as HBRUSH;
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        wc.hIcon = LoadIconW(wc.hInstance, 101usize as *const u16);
        let name = w("StarLyricPanel");
        wc.lpszClassName = name.as_ptr();
        RegisterClassW(&wc);
        let panel = window(
            "StarLyricPanel",
            title,
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
            0,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            680,
            660,
            null_mut(),
            0,
        );
        let dark = 1i32;
        windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            panel,
            20,
            (&dark as *const i32).cast(),
            4,
        );
        let overlay = window(
            "STATIC",
            "",
            WS_POPUP,
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            0,
            0,
            1,
            1,
            null_mut(),
            0,
        );
        assert!(!panel.is_null() && !overlay.is_null());
        let mut f: LOGFONTW = zeroed();
        f.lfHeight = -17;
        let family = w("Microsoft YaHei UI");
        f.lfFaceName[..family.len()].copy_from_slice(&family);
        let font = CreateFontIndirectW(&f);
        let mut controls = vec![];
        for (id, label) in [
            "星涟歌词    /    60 FPS",
            "全屏覆盖",
            "演示模式",
            "← 左移",
            "↑ 上移",
            "↓ 下移",
            "右移 →",
            "位置复位",
            "切换显示器",
            "歌词提前",
            "歌词延后",
            "打开歌词目录",
            "重新匹配",
            "隐藏浮层",
            "退出程序",
            "位置",
            "播放状态",
            "60 FPS   ·   关闭窗口后驻留托盘",
            "媒体来源",
            "调整步长",
            "麦克风律动   ·   已关闭",
            "在线歌词",
            "分辨率",
            "开机启动",
            "字体",
            "中文与译文",
            "QQ 歌词",
        ]
        .iter()
        .enumerate()
        {
            let (x, y, ww, hh) = ui::layout(id);
            let c = window(
                "BUTTON",
                label,
                WS_VISIBLE
                    | WS_CHILD
                    | BS_OWNERDRAW as u32
                    | if matches!(id, 0 | 15..=17) {
                        WS_DISABLED
                    } else {
                        0
                    },
                0,
                x as i32,
                y as i32,
                ww,
                hh,
                panel,
                id as i32,
            );
            SendMessageW(c, WM_SETFONT, font as usize, 1);
            controls.push(c);
        }
        let mut tray: NOTIFYICONDATAW = zeroed();
        tray.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        tray.hWnd = panel;
        tray.uID = 1;
        tray.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        tray.hIcon = LoadImageW(
            wc.hInstance,
            101usize as *const u16,
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_SHARED,
        );
        tray.uCallbackMessage = WM_APP;
        let tip = w("星涟歌词 · 左键设置 / 右键退出");
        tray.szTip[..tip.len()].copy_from_slice(&tip);
        if !test {
            Shell_NotifyIconW(NIM_ADD, &tray);
            if !silent {
                ShowWindow(panel, SW_SHOW);
            }
            media::start();
        }
        let dir = if test {
            std::env::current_dir().unwrap()
        } else {
            home()
        };
        if !test {
            let _ = fs::create_dir_all(dir.join("Lyrics"));
        }
        let cfg = dir.join("settings.txt");
        let loaded = fonts::load();
        let mut opts = [0; 11];
        if let Ok(raw) = fs::read_to_string(&cfg) {
            for (v, s) in opts.iter_mut().zip(raw.split_whitespace()) {
                *v = s.parse::<i32>().unwrap_or(0).clamp(-32000, 32000)
            }
        }
        let [mut dx, mut dy, mut full, mut screen, mut offset, mut source, mut net, mut mode, mut style, mut extra, mut direct] =
            opts;
        full = (full != 0) as i32;
        net = (net != 0) as i32;
        extra = (extra != 0) as i32;
        direct = (direct != 0) as i32;
        mode = mode.rem_euclid(RES.len() as i32);
        source = source.rem_euclid(6);
        media::SOURCE.store(source as usize, Ordering::Relaxed);
        style = style.rem_euclid(edition::COUNT);
        if test && edition::COUNT == 3 {
            style = 2;
        }
        fonts::STYLE.store(style, Ordering::Relaxed);
        let mut auto = !test && startup::enabled();
        let mut knob = if auto { 1f32 } else { 0. };
        ui::SWITCH.store(knob.to_bits() as i32, Ordering::Relaxed);
        let mut step = 10;
        let mut demo = test;
        let mut hidden = false;
        let sample=lrc("[00:00]晚风轻轻吹过了城市尽头的星河\n[00:04]We follow the light beyond the city\n[00:04]我们追着光，走向城市的另一端\n[00:08]A quiet road is calling us home\n[00:08]静静的路带我们回家\n[00:12]晚风轻轻吹过了城市尽头的星河");
        let mut song = String::new();
        let mut current_token = String::new();
        let mut retries = 0u32;
        let mut retry_at = None::<Instant>;
        let mut lookup_ran = false;
        const RETRY_DELAYS: [u64; 6] = [2, 3, 5, 8, 12, 15];
        let mut pending = None;
        let mut message = "";
        let mut source_label = "本地";
        let mut waiting = 0;
        let mut started = Instant::now();
        let mut lyrics = vec![];
        let mut surface = None::<Surface>;
        let mut bands = [0f32; 96];
        let mut msg: MSG = zeroed();
        let start = Instant::now();
        let mut deadline = start;
        let mut refresh = true;
        let mut visible = true;
        let mut frames = 0;
        let mut last = Instant::now();
        let mut status = String::from("等待播放 · 频谱跟随默认输出设备");
        let mut area: RECT = zeroed();
        let mut bottom = 0;
        windows_sys::Win32::Media::timeBeginPeriod(1);
        loop {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let goal = if auto { 1.0 } else { 0.0 };
            if knob != goal {
                knob += (goal - knob) * 0.34;
                if (knob - goal).abs() < 0.005 {
                    knob = goal
                }
                ui::SWITCH.store(knob.to_bits() as i32, Ordering::Relaxed);
                InvalidateRect(controls[23], null(), 0);
            }
            let cmd = CMD.swap(0, Ordering::Relaxed);
            match cmd {
                1 => full = 1 - full,
                2 => demo = !demo,
                3 => dx -= step,
                4 => dy -= step,
                5 => dy += step,
                6 => dx += step,
                7 => {
                    dx = 0;
                    dy = 0;
                    offset = 0
                }
                8 => screen += 1,
                9 => offset += 100,
                10 => offset -= 100,
                11 => {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(dir.join("Lyrics"))
                        .spawn();
                }
                12 => {
                    song.clear();
                    retry_at = None;
                    retries = 0;
                }
                13 => hidden = !hidden,
                18 => {
                    source = (source + 1) % 6;
                    media::SOURCE.store(source as usize, Ordering::Relaxed);
                    song.clear();
                    retry_at = None;
                    retries = 0;
                }
                19 => {
                    step = match step {
                        10 => 100,
                        100 => 1,
                        _ => 10,
                    }
                }
                20 => {
                    media::toggle();
                    if media::enabled() {
                        demo = false;
                    }
                }
                21 => {
                    if net==1{net=0;}else if MessageBoxW(panel,w("启用后，未匹配本地歌词时将向 LRCLIB 发送曲名和歌手，用于查询同步文字歌词。不会发送音频。是否启用？").as_ptr(),w("在线歌词").as_ptr(),MB_YESNO|MB_ICONQUESTION)==IDYES{net=1;}
                    song.clear();
                    pending = None;
                    waiting = 0;
                    retry_at = None;
                    retries = 0;
                }
                22 => {
                    let choice = popup(panel, Some((controls[22], mode)));
                    if (100..100 + RES.len() as i32).contains(&choice) {
                        mode = choice - 100;
                    }
                }
                23 => {
                    if !test && startup::change(!auto) {
                        auto = !auto
                    } else if !test {
                        MessageBoxW(
                            panel,
                            w("未能更改当前用户启动项。").as_ptr(),
                            w("星涟歌词").as_ptr(),
                            MB_OK,
                        );
                    }
                }
                24 => {
                    style = (style + 1) % edition::COUNT;
                    fonts::STYLE.store(style, Ordering::Relaxed);
                    surface = None;
                }
                25 => {
                    if extra==1{extra=0;}else if MessageBoxW(panel,w("允许向网易云音乐发送当前及后续播放的歌名、歌手，用于查询中文歌词和已有译文吗？不发送音频。可随时关闭。").as_ptr(),w("启用中文与译文来源").as_ptr(),MB_YESNO|MB_ICONQUESTION)==IDYES{extra=1;}
                    song.clear();
                    pending = None;
                    retry_at = None;
                    retries = 0;
                }
                26 => {
                    if direct==1{direct=0;}else if MessageBoxW(panel,w("允许在 QQ 音乐播放时向 QQ 音乐查询曲名、歌手及同步文字歌词吗？开启后记住选择，无需逐首确认。不会发送音频。").as_ptr(),w("QQ 音乐歌词").as_ptr(),MB_YESNO|MB_ICONQUESTION)==IDYES{direct=1;}
                    song.clear();
                    pending = None;
                    waiting = 0;
                    retry_at = None;
                    retries = 0;
                }
                14 => break,
                _ => {}
            }
            let t = start.elapsed().as_secs_f32();
            if cmd != 0 || refresh || last.elapsed().as_millis() >= 250 {
                last = Instant::now();
                refresh = false;
                let mut monitors: Vec<MONITORINFO> = vec![];
                EnumDisplayMonitors(
                    null_mut(),
                    null(),
                    Some(monitor),
                    &mut monitors as *mut _ as isize,
                );
                if monitors.is_empty() {
                    break;
                }
                screen = screen.rem_euclid(monitors.len() as i32);
                let info = &monitors[screen as usize];
                area = info.rcMonitor;
                let width = area.right - area.left;
                let height = area.bottom - area.top;
                let fg = GetForegroundWindow();
                let mut r: RECT = zeroed();
                GetWindowRect(fg, &mut r);
                let mut cls = [0u16; 128];
                let z = GetClassNameW(fg, cls.as_mut_ptr(), 128);
                let fs_mode = fg != panel
                    && fg != overlay
                    && r.left <= area.left
                    && r.right >= area.right
                    && r.top <= area.top
                    && r.bottom >= area.bottom
                    && !matches!(
                        String::from_utf16_lossy(&cls[..z as usize]).as_str(),
                        "Progman" | "WorkerW" | "Shell_TrayWnd"
                    );
                bottom = if fs_mode {
                    area.bottom
                } else {
                    info.rcWork.bottom
                };
                let (vw, vh) = if mode == 0 {
                    (width, height)
                } else {
                    RES[mode as usize]
                };
                let scale = (vh as f32 / 1440.)
                    .min(width as f32 / 1700.)
                    .clamp(0.45, 3.);
                let pitch = (8. * scale * width as f32 / vw as f32)
                    .round()
                    .clamp(3., 32.) as i32;
                if surface.as_ref().map_or(true, |s| {
                    s.width != width || s.scale != scale || s.pitch != pitch
                }) {
                    let mut fresh = Surface::new(width, vh);
                    fresh.pitch = pitch;
                    surface = Some(fresh);
                }
                dx = dx.clamp(-width / 2, width / 2);
                dy = dy.clamp(
                    area.top - bottom + surface.as_ref().unwrap().height,
                    area.bottom - info.rcWork.bottom,
                );
                visible = !hidden && (!fs_mode || full == 1);
                if !test || frames == 0 {
                    if visible && !test {
                        SetWindowPos(
                            overlay,
                            HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                        );
                    } else {
                        ShowWindow(overlay, SW_HIDE);
                    }
                    if cmd != 0 {
                        let _ = fs::write(
                            &cfg,
                            format!(
                                "{dx} {dy} {full} {screen} {offset} {source} {net} {mode} {style} {extra} {direct}"
                            ),
                        );
                    }
                    let set = |id: usize, v: &str| {
                        SetWindowTextW(controls[id], w(v).as_ptr());
                    };
                    set(
                        1,
                        if full == 1 {
                            "全屏覆盖　已开启"
                        } else {
                            "全屏覆盖　已关闭"
                        },
                    );
                    set(2, if demo { "结束演示" } else { "预览动效" });
                    set(
                        13,
                        if hidden {
                            "显示浮层"
                        } else {
                            "隐藏浮层"
                        },
                    );
                    set(
                        15,
                        &format!(
                            "屏 {} · {}×{}    X {:+}    Y {:+}    歌词 {:+} ms",
                            screen + 1,
                            width,
                            height,
                            dx,
                            dy,
                            offset
                        ),
                    );
                    set(16, &status);
                    set(
                        26,
                        if direct == 1 {
                            "QQ 歌词 · 已开启"
                        } else {
                            "QQ 歌词 · 关闭"
                        },
                    );
                    set(20, media::mic_label());
                    set(
                        21,
                        if net == 1 {
                            "LRCLIB · 已开启"
                        } else {
                            "LRCLIB · 关闭"
                        },
                    );
                    set(18, &format!("来源 · {}", media::SOURCES[source as usize]));
                    set(19, &format!("步长 {step} px"));
                    set(22, &format!("分辨率 · {} ▾", preset(mode as usize)));
                    set(24, &format!("字体 · {}", fonts::label()));
                    set(
                        25,
                        if extra == 1 {
                            "网易云 · 已开启"
                        } else {
                            "网易云 · 关闭"
                        },
                    );
                    if test {
                        set(2, "预览动效");
                        ui::preview(&controls);
                    }
                }
            }
            if visible {
                let track = media::TRACK.lock().unwrap().clone();
                let now = Instant::now();
                let mut pos = t as f64 % 12.;
                let mut heading = String::new();
                let mut by = String::new();
                if demo {
                    status = "演示中 · 模拟节拍".into()
                } else if let Some(track) = track {
                    let name = track.title.clone();
                    let artist = track.artist.clone();
                    let duration = track.duration;
                    let is_qq =
                        track.app.to_lowercase().contains("qqmusic") || source == 2;
                    heading = name.clone();
                    by = artist.clone();
                    let token = format!("{} / {name} / {artist}", track.id);
                    if current_token != token {
                        current_token = token.clone();
                        retries = 0;
                        retry_at = None;
                        song.clear();
                    }
                    // 换曲/启动瞬间 SMTC 可能仍带着上一首的时长或空会话，
                    // 首次查询会误判为未匹配；只要歌曲没变且还没拿到歌词，
                    // 就按退避间隔自动重试，直到拿到歌词或次数用尽。
                    if song == token
                        && waiting == 0
                        && lyrics.is_empty()
                        && retries < RETRY_DELAYS.len() as u32
                    {
                        if retry_at.is_some_and(|at| now >= at) {
                            retries += 1;
                            retry_at = None;
                            song.clear();
                        }
                    }
                    if song != token {
                        song = token;
                        lyrics = lookup(&name, &artist);
                        source_label = "本地";
                        started = Instant::now();
                        retry_at = None;
                        let (tx, rx) = std::sync::mpsc::channel();
                        waiting = 0;
                        let use_qq = is_qq && direct == 1;
                        let use_lrclib = !is_qq && net == 1;
                        let bilingual_local =
                            lyrics.iter().any(|(_, s)| !pair(s, "").1.is_empty());
                        // 始终先查本地；本地没有时才按已开启的来源查询。
                        // QQ 音乐只走 QQ 自身歌词接口，SMTC 只提供曲目信息与播放进度。
                        for (allowed, provider) in [
                            (use_qq && lyrics.is_empty(), "QQ 歌词"),
                            (use_lrclib && lyrics.is_empty(), "LRCLIB"),
                            (!is_qq && extra == 1 && !bilingual_local, "网易云"),
                        ] {
                            if !allowed || name.is_empty() {
                                continue;
                            }
                            waiting += 1;
                            let send = tx.clone();
                            let query = name.clone();
                            let who = artist.clone();
                            std::thread::spawn(move || {
                                let res = if provider == "QQ 歌词" {
                                    qq::search(&query, &who, duration)
                                } else if provider == "LRCLIB" {
                                    online::search(&query, &who, duration)
                                } else {
                                    online::extra(&query, &who, duration)
                                };
                                let _ = send.send((provider, res));
                            });
                        }
                        lookup_ran = waiting > 0;
                        pending = Some(rx);
                        message = if waiting > 0 {
                            "查询中"
                        } else if lyrics.is_empty() {
                            if is_qq {
                                "QQ 歌词未开启 · 可在菜单开启 QQ 歌词"
                            } else {
                                "未匹配本地歌词 · 可启用在线歌词来源"
                            }
                        } else {
                            ""
                        };
                    }
                    if waiting > 0 && started.elapsed().as_secs() > 15 {
                        pending = None;
                        waiting = 0;
                        message = "请求超时 · 请重新匹配";
                    }
                    if let Some(rx) = &pending {
                        while let Ok((provider, result)) = rx.try_recv() {
                            waiting -= 1;
                            match result {
                                Ok(rows) if rows.iter().any(|(_, s)| !s.is_empty()) => {
                                    let bilingual =
                                        rows.iter().any(|(_, s)| !pair(s, "").1.is_empty());
                                    if lyrics.is_empty()
                                        || (source_label != "本地"
                                            && bilingual
                                            && !lyrics
                                                .iter()
                                                .any(|(_, s)| !pair(s, "").1.is_empty()))
                                    {
                                        lyrics = rows;
                                        source_label = provider;
                                    } else if bilingual && source_label == "本地" {
                                        for (_, line) in &mut lyrics {
                                            if !pair(line, "").1.is_empty() {
                                                continue;
                                            }
                                            if let Some(tr) = rows.iter().find_map(|(_, s)| {
                                                let (a, b) = pair(s, "");
                                                if !b.is_empty()
                                                    && online::key(a) == online::key(line)
                                                {
                                                    Some(b)
                                                } else {
                                                    None
                                                }
                                            }) {
                                                line.push('\n');
                                                line.push_str(tr);
                                            }
                                        }
                                    }
                                }
                                Err(_) => message = "来源请求失败 · 可重新匹配",
                                _ => {}
                            }
                        }
                        if waiting == 0 && message == "查询中" {
                            message = if is_qq {
                                if direct != 1 {
                                    "QQ 歌词未开启 · 可在菜单开启 QQ 歌词"
                                } else {
                                    "QQ 未匹配同步歌词 · 可重新匹配"
                                }
                            } else if extra == 1 {
                                "无匹配同步歌词 · 可导入 LRC"
                            } else {
                                "未匹配 · 可开启在线歌词或中文与译文"
                            }
                        }
                    }
                    if lookup_ran
                        && waiting == 0
                        && lyrics.is_empty()
                        && retries < RETRY_DELAYS.len() as u32
                        && retry_at.is_none()
                    {
                        retry_at = Some(
                            Instant::now()
                                + std::time::Duration::from_secs(RETRY_DELAYS[retries as usize]),
                        );
                    }
                    pos = track.position_at(now) + offset as f64 / 1000.;
                    status = if lyrics.is_empty() {
                        format!(
                            "{} · {}",
                            if waiting > 0 { "查询中" } else { message },
                            heading
                        )
                    } else {
                        format!(
                            "{} · {} · {}",
                            source_label,
                            if lyrics.iter().any(|(_, s)| !pair(s, "").1.is_empty()) {
                                "双语同步"
                            } else if waiting > 0 {
                                "匹配译文中"
                            } else {
                                "原文同步"
                            },
                            heading
                        )
                    };
                } else {
                    // 播放器关闭 SMTC 或退出后：解除会话连接、清掉旧歌词，
                    // 但保留桌面歌词窗口本身，显示待连接占位，等待重新连接。
                    heading = "已与播放器断开连接".into();
                    by = "等待音乐软件重新提供 SMTC 媒体会话".into();
                    lyrics.clear();
                    pending = None;
                    waiting = 0;
                    song.clear();
                    current_token.clear();
                    retry_at = None;
                    retries = 0;
                    lookup_ran = false;
                    source_label = "未连接";
                    message = "未连接媒体会话";
                    status = "已断开与播放器的连接 · 歌词窗口保持显示".into();
                }
                let lines = if demo { &sample } else { &lyrics };
                let idx = current(lines, pos);
                let (line, next, age, len) = if idx > 0 {
                    let (at, txt) = &lines[idx - 1];
                    let next = lines.get(idx);
                    let original = txt.as_str();
                    let translation = next.map_or("", |v| v.1.as_str());
                    (
                        original,
                        translation,
                        (pos - at) as f32,
                        next.map_or(12., |x| (x.0 - at) as f32),
                    )
                } else {
                    (heading.as_str(), by.as_str(), 1., 100.)
                };
                let mut levels = *media::LEVEL.lock().unwrap();
                media::mix(&mut levels);
                for (i, b) in bands.iter_mut().enumerate() {
                    let a = i as f32 / 96.;
                    let v = if demo {
                        levels[i].max(
                            0.14 + 0.55 * (a * 13. - t * 2.).sin().powi(6)
                                + 0.23 * (t * 6.283).cos().powi(8)
                                + 0.2 * (a * 35. - t * 3.).cos().powi(6),
                        )
                    } else {
                        levels[i]
                    };
                    *b += (v - *b) * if v > *b { 0.54 } else { 0.13 };
                }
                let s = surface.as_ref().unwrap();
                s.frame(
                    overlay,
                    area.left + dx,
                    (bottom - s.height + dy).min(area.bottom - s.height),
                    t,
                    &bands,
                    line,
                    next,
                    age,
                    len,
                );
                frames += 1;
            }
            if test && frames == 2 {
                let snap = Surface::new(3440, 1440);
                snap.frame(
                    overlay,
                    0,
                    0,
                    0.,
                    &[0.35; 96],
                    "We follow the light beyond the city\n我们追着光，走向城市的另一端",
                    "A quiet road is calling us home\n静静的路带我们回家",
                    1.85,
                    4.,
                );
                assert_eq!(
                    snap.masks.borrow()[1].text,
                    "A quiet road is calling us home"
                );
                assert_eq!(snap.masks.borrow()[2].text, "我们追着光，走向城市的另一端");
                fs::write(
                    "three.raw",
                    std::slice::from_raw_parts(snap.p.cast::<u8>(), 3440 * 194 * 4),
                )
                .unwrap();
            }
            if test && frames >= 180 {
                fs::write(
                    "timing.txt",
                    format!(
                        "{} frames in {:?}, {} fonts",
                        frames,
                        start.elapsed(),
                        loaded
                    ),
                )
                .unwrap();
                break;
            }
            deadline += Duration::from_nanos(if visible { 16666667 } else { 50000000 });
            if deadline < Instant::now() {
                deadline = Instant::now()
            } else {
                std::thread::sleep(deadline.saturating_duration_since(Instant::now()))
            }
        }
        windows_sys::Win32::Media::timeEndPeriod(1);
        if !test {
            Shell_NotifyIconW(NIM_DELETE, &tray);
        }
        DestroyWindow(overlay);
        DestroyWindow(panel);
        DeleteObject(font);
    }
}

#[test]
fn stamps() {
    let rows = lrc("\u{feff}[offset:100]\n[00:03.30][00:01.10]星\n[00:02.00]河");
    assert_eq!(rows.len(), 3);
    assert!((rows[0].0 - 1.).abs() < 0.001);
    assert_eq!(rows[1].1, "河");
}
#[test]
fn enhanced_and_colon_stamps_are_clean() {
    let rows = lrc("[00:01.00]<00:01.00>Hello <00:01.50>world\n[00:02:50]Next");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].1, "Hello world");
    assert!((rows[1].0 - 2.5).abs() < 0.001);
    assert_eq!(rows[1].1, "Next");
    assert_eq!(strip_word_tags("A <b> B <00:01.50>c"), "A <b> B c");
}
#[test]
fn local_lyrics_encodings() {
    let mut le = vec![0xFF, 0xFE];
    for u in "[00:01.00]星".encode_utf16() {
        le.extend(u.to_le_bytes());
    }
    let mut be = vec![0xFE, 0xFF];
    for u in "[00:01.00]河".encode_utf16() {
        be.extend(u.to_be_bytes());
    }
    assert!(lrc(&decode_text(&le)).iter().any(|(_, s)| s == "星"));
    assert!(lrc(&decode_text(&be)).iter().any(|(_, s)| s == "河"));
    assert_eq!(decode_text(&[0xD0, 0xC7]), "星");
    assert_eq!(decode_text(&[0xEF, 0xBB, 0xBF, b'a']), "a");
}
#[test]
fn resolutions() {
    unsafe {
        let h = window(
            "STATIC",
            "",
            WS_POPUP,
            WS_EX_LAYERED,
            0,
            0,
            1,
            1,
            null_mut(),
            0,
        );
        for (width, height) in [
            (1366, 768),
            (1600, 900),
            (1920, 1080),
            (1920, 1200),
            (2560, 1080),
            (2560, 1440),
            (2560, 1600),
            (3440, 1440),
            (3840, 2160),
            (5120, 1440),
        ] {
            let s = Surface::new(width, height);
            s.frame(
                h,
                0,
                0,
                1.,
                &[0.63; 96],
                "晚风轻轻吹过了城市尽头的星河",
                "等天亮以后我们再出发",
                2.,
                4.,
            );
            let pixels = std::slice::from_raw_parts(s.p, (width * s.height) as usize);
            assert!(
                pixels[..(width * s.height / 2) as usize]
                    .iter()
                    .filter(|v| **v != 0)
                    .count()
                    > 20
            );
            s.frame(
                h,
                0,
                0,
                1.,
                &[0.35; 96],
                "We follow the light beyond the city\n我们追着光，走向城市的另一端",
                "A quiet road is calling us home",
                1.85,
                4.,
            );
            {
                let masks = s.masks.borrow();
                assert!(masks[0].ink() > masks[2].ink());
                assert_eq!(masks[1].text, "A quiet road is calling us home");
            }
            if width == 3440 {
                let count = pixels.len();
                s.frame(
                    h,
                    0,
                    0,
                    1.,
                    &[0.02; 96],
                    "STAY (Explicit)",
                    "The Kid LAROI / Justin Bieber",
                    1.,
                    100.,
                );
                assert!(s.masks.borrow()[0].width < 480);
                s.frame(
                    h,
                    0,
                    0,
                    1.,
                    &[0.38; 96],
                    "We follow the light beyond the city\n我们追着光，走向城市的另一端",
                    "A quiet road is calling us home",
                    1.8,
                    4.,
                );
                fs::write(
                    "stay.raw",
                    std::slice::from_raw_parts(s.p.cast::<u8>(), count * 4),
                )
                .unwrap();
                fs::write(
                    "sample.raw",
                    std::slice::from_raw_parts(s.p.cast::<u8>(), count * 4),
                )
                .unwrap()
            }
        }
        DestroyWindow(h);
    }
}

#[test]
fn timeline() {
    let v = lrc("[00:06]第一句\n[00:08.50]第二句");
    assert_eq!(current(&v, 4.), 0);
    assert_eq!(current(&v, 6.), 1);
    assert_eq!(current(&v, 8.5), 2);
    assert_eq!(current(&v, 7.), 1);
    assert_eq!(online::clean("STAY （Explicit）"), "STAY");
}
#[test]
#[ignore]
fn connection() {
    assert!(
        online::search("StarLyricConnectionTestQ7X3", "TestArtistZ98", 1.)
            .unwrap()
            .is_empty()
    );
}
const RES: [(i32, i32); 11] = [
    (0, 0),
    (1366, 768),
    (1600, 900),
    (1920, 1080),
    (1920, 1200),
    (2560, 1080),
    (2560, 1440),
    (2560, 1600),
    (3440, 1440),
    (3840, 2160),
    (5120, 1440),
];
fn preset(i: usize) -> String {
    let (x, y) = RES[i];
    if i == 0 {
        "自动".into()
    } else {
        format!("{x}×{y}")
    }
}
unsafe fn popup(owner: HWND, settings: Option<(HWND, i32)>) -> i32 {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return 0;
    }
    let mut pos: POINT = zeroed();
    GetCursorPos(&mut pos);
    if let Some((button, current)) = settings {
        let mut r = zeroed();
        GetWindowRect(button, &mut r);
        pos.x = r.left;
        pos.y = r.bottom;
        for i in 0..RES.len() {
            AppendMenuW(
                menu,
                MF_STRING | if i as i32 == current { MF_CHECKED } else { 0 },
                100 + i,
                w(&preset(i)).as_ptr(),
            );
        }
    } else {
        AppendMenuW(menu, MF_STRING, 1, w("打开设置").as_ptr());
        AppendMenuW(menu, MF_SEPARATOR, 0, null());
        AppendMenuW(menu, MF_STRING, 14, w("退出程序").as_ptr());
    }
    SetForegroundWindow(owner);
    let result = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
        pos.x,
        pos.y,
        0,
        owner,
        null(),
    );
    PostMessageW(owner, WM_NULL, 0, 0);
    DestroyMenu(menu);
    result
}

#[test]
fn translation() {
    let a = lrc("[00:01]跟随微光\n[00:01]Follow the glow\n[00:04]Next");
    assert_eq!(a.len(), 2);
    assert_eq!(pair(&a[0].1, "Next"), ("Follow the glow", "跟随微光"));
    assert_eq!(pair("Hello / 你好", "Next"), ("Hello", "你好"));
    assert_eq!(pair("Hello", "Next"), ("Hello", "Next"));
}

#[test]
fn translation_variants() {
    let a = lrc("[00:00.1]Morning\n清晨\n[00:03]Wind\n微风");
    assert_eq!(a[0].1, "Morning\n清晨");
    assert_eq!(a[1].1, "Wind\n微风");
    let mut b = lrc("[00:01]Morning\n[00:04]Wind");
    merge_translation(&mut b, &lrc("[00:01.12]清晨\n[00:07]微风"));
    assert_eq!(b[0].1, "Morning\n清晨");
    assert_eq!(b[1].1, "Wind");
}
