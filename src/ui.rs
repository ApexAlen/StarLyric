use super::*;
use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;
pub const BG: u32 = 0x101521;
fn rgb(v: u32) -> u32 {
    v.swap_bytes() >> 8
}
unsafe fn block(dc: HDC, x: i32, y: i32, width: i32, height: i32, r: i32, c: u32) {
    let b = CreateSolidBrush(rgb(c));
    let ob = SelectObject(dc, b);
    let op = SelectObject(dc, GetStockObject(NULL_PEN));
    RoundRect(dc, x, y, x + width + 1, y + height + 1, r, r);
    SelectObject(dc, op);
    SelectObject(dc, ob);
    DeleteObject(b);
}
unsafe fn txt(
    dc: HDC,
    s: &str,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    size: i32,
    c: u32,
    center: bool,
) {
    let mut f: LOGFONTW = zeroed();
    f.lfHeight = -size;
    f.lfWeight = if size >= 18 { 650 } else { 400 };
    let family = w("Microsoft YaHei UI");
    f.lfFaceName[..family.len()].copy_from_slice(&family);
    let font = CreateFontIndirectW(&f);
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, rgb(c));
    let mut rc = RECT {
        left: x,
        top: y,
        right: x + width,
        bottom: y + height,
    };
    DrawTextW(
        dc,
        w(s).as_ptr(),
        -1,
        &mut rc,
        DT_SINGLELINE
            | DT_NOPREFIX
            | DT_VCENTER
            | DT_END_ELLIPSIS
            | if center { DT_CENTER } else { 0 },
    );
    SelectObject(dc, old);
    DeleteObject(font);
}
pub unsafe fn panel(dc: HDC) {
    block(dc, 0, 0, 1000, 1000, 0, BG);
    for i in 0..7 {
        let h = [10, 22, 32, 18, 38, 24, 12][i];
        block(
            dc,
            26 + i as i32 * 7,
            42 - h / 2,
            4,
            h,
            4,
            if i < 4 { 0x63e8ef } else { 0xa691ff },
        );
    }
    txt(dc, "星涟歌词", 94, 18, 160, 44, 25, 0xf1f6ff, false);
    txt(dc, "V0.8.4", 208, 20, 60, 41, 14, 0x91abca, false);
    for (y, height, title) in [
        (86, 137, "声音与显示"),
        (239, 161, "浮层位置"),
        (416, 127, "歌词同步"),
    ] {
        block(dc, 22, y, 616, height, 24, 0x192233);
        block(dc, 42, y + 20, 4, 17, 4, 0x6ce0ec);
        txt(dc, title, 57, y + 11, 160, 34, 18, 0xe6eeff, false);
    }
    txt(
        dc,
        "仅手动启用麦克风，本机分析，不保存声音",
        235,
        97,
        389,
        34,
        14,
        0x92a7c7,
        false,
    );
}
pub fn layout(id: usize) -> (i32, i32, i32, i32) {
    let i = id as i32;
    match id {
        2 => (418, 24, 108, 36),
        13 => (536, 24, 102, 36),
        21 => (470, 425, 148, 35),
        26 => (149, 425, 155, 35),
        25 => (311, 425, 151, 35),
        20 => (42, 140, 202, 42),
        1 => (254, 140, 171, 42),
        18 => (435, 140, 183, 42),
        16 => (42, 186, 575, 29),
        15 => (182, 252, 436, 28),
        3..=6 => (42 + (i - 3) * 146, 291, 137, 40),
        7 => (42, 344, 102, 39),
        8 => (152, 344, 116, 39),
        19 => (276, 344, 119, 39),
        22 => (403, 344, 215, 39),
        9..=12 => (42 + (i - 9) * 146, 470, 137, 43),
        17 => (22, 559, 278, 35),
        23 => (265, 21, 140, 42),
        24 => (304, 559, 204, 35),
        14 => (520, 559, 118, 35),
        _ => (0, 0, 0, 0),
    }
}
pub unsafe fn item(p: *const DRAWITEMSTRUCT) {
    let p = &*p;
    let dc = p.hDC;
    let id = p.CtlID as usize;
    let mut label = [0; 256];
    let n = GetWindowTextW(p.hwndItem, label.as_mut_ptr(), 256);
    let s = String::from_utf16_lossy(&label[..n as usize]);
    let (_, _, width, height) = layout(id);
    let base = if matches!(id, 2 | 13 | 14 | 17 | 23 | 24) {
        BG
    } else {
        0x192233
    };
    if id == 23 {
        draw_toggle(dc);
        return;
    }
    block(dc, 0, 0, width, height, 0, base);
    if matches!(id, 15..=17) {
        txt(
            dc,
            &s,
            0,
            0,
            width,
            height,
            14,
            if id == 16 { 0xaabedb } else { 0x95a9c8 },
            false,
        );
        return;
    }
    let active = s.contains("已开启") || s.contains("结束演示") || s.contains("连接中");
    let primary = id == 2 || active;
    let bg = if p.itemState & 1 != 0 {
        0x547b99
    } else if primary {
        0x69dfe7
    } else if id == 20 {
        0x35416a
    } else {
        0x28364e
    };
    block(dc, 0, 0, width, height, 14, bg);
    txt(
        dc,
        &s,
        2,
        0,
        width - 4,
        height,
        16,
        if primary {
            0x102733
        } else if id == 14 || s.contains("不可用") {
            0xffabba
        } else {
            0xe3ecff
        },
        true,
    );
}
pub unsafe fn preview(controls: &[HWND]) {
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: 40,
        biWidth: 660,
        biHeight: -610,
        biPlanes: 1,
        biBitCount: 32,
        ..zeroed()
    };
    let dc = CreateCompatibleDC(null_mut());
    let mut p = null_mut();
    let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut p, null_mut(), 0);
    let old = SelectObject(dc, bmp);
    panel(dc);
    for (i, h) in controls.iter().enumerate().skip(1) {
        let (x, y, _, _) = layout(i);
        SetViewportOrgEx(dc, x, y, null_mut());
        let mut d: DRAWITEMSTRUCT = zeroed();
        d.CtlID = i as u32;
        d.hDC = dc;
        d.hwndItem = *h;
        item(&d);
    }
    GdiFlush();
    fs::write(
        "panel.raw",
        std::slice::from_raw_parts(p.cast::<u8>(), 660 * 610 * 4),
    )
    .unwrap();
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
}

pub static SWITCH: AtomicI32 = AtomicI32::new(0);
unsafe fn draw_toggle(dc: HDC) {
    let t = f32::from_bits(SWITCH.load(Ordering::Relaxed) as u32);
    let mut pixels = [BG; 140 * 42];
    fn mix(a: u32, b: u32, t: f32) -> u32 {
        let mut v = 0;
        for shift in [0, 8, 16] {
            let x = ((a >> shift) & 255) as f32;
            let y = ((b >> shift) & 255) as f32;
            v |= ((x + (y - x) * t.clamp(0., 1.)).round() as u32) << shift;
        }
        v
    }
    let c = mix(0x465674, 0x56dfdf, t);
    for j in 0..42 {
        for i in 0..60 {
            let x = i as f32 + 0.5;
            let y = j as f32 - 20.5;
            let rim = 13.3 - (x - x.clamp(16., 41.)).hypot(y);
            let dot = (x - 16. - 25. * t).hypot(y);
            let base = mix(BG, c, rim);
            let shaded = mix(base, 0x142843, 0.27 * (12. - dot).clamp(0., 1.));
            pixels[j * 140 + i] = mix(shaded, 0xf7fbff, 10.3 - dot);
        }
    }
    let mut bi: BITMAPINFO = zeroed();
    bi.bmiHeader = BITMAPINFOHEADER {
        biSize: 40,
        biWidth: 140,
        biHeight: -42,
        biPlanes: 1,
        biBitCount: 32,
        ..zeroed()
    };
    StretchDIBits(
        dc,
        0,
        0,
        58,
        42,
        0,
        0,
        58,
        42,
        pixels.as_ptr().cast(),
        &bi,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
    block(dc, 58, 0, 82, 42, 0, BG);
    txt(dc, "开机启动", 59, 0, 81, 42, 16, 0xe6efff, true);
}
