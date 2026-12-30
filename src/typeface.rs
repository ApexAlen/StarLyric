use super::*;
#[derive(Default)]
pub struct Mask {
    pub text: String,
    pub width: i32,
    height: i32,
    first: i32,
    last: i32,
    requested: i32,
    coverage: Vec<u8>,
    shadow: Vec<u8>,
}
impl Mask {
    pub unsafe fn update(
        &mut self,
        text: &str,
        small: bool,
        scale: f32,
        limit: i32,
        requested: i32,
    ) {
        if self.text == text && self.requested == requested {
            return;
        }
        self.text = text.to_owned();
        self.requested = requested;
        let english = text.chars().all(|c| (c as u32) < 0x2e80);
        let name = if small && !english {
            "Microsoft YaHei UI"
        } else if english {
            "Segoe UI"
        } else if std::path::Path::new(r"C:\Windows\Fonts\STKAITI.TTF").exists() {
            "华文楷体"
        } else {
            "楷体"
        };
        let dc = CreateCompatibleDC(null_mut());
        let mut f: LOGFONTW = zeroed();
        let family = w(fonts::choose(text, small, name));
        f.lfFaceName[..family.len()].copy_from_slice(&family);
        let size = if requested > 0 {
            requested as f32
        } else {
            match (small, english) {
                (true, false) => 22.,
                (true, _) => 25.,
                (false, true) => 44.,
                _ => 54.,
            }
        };
        f.lfHeight = -(size * scale * 5.).round() as i32;
        f.lfQuality = ANTIALIASED_QUALITY;
        f.lfWeight = if english { 500 } else { 400 };
        let mut font = CreateFontIndirectW(&f);
        let prev = SelectObject(dc, font);
        let mut t = w(&text.chars().take(180).collect::<String>());
        let mut sz: SIZE = zeroed();
        GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32 - 1, &mut sz);
        let cap = (limit as f32 * 0.82)
            .min(scale * if small && requested == 0 { 850. } else { 1070. })
            as i32
            * 5;
        if sz.cx > cap {
            f.lfHeight = ((f.lfHeight as f32 * cap as f32 / sz.cx as f32).round() as i32)
                .min(-(scale * if small { 80. } else { 115. }) as i32);
            SelectObject(dc, prev);
            DeleteObject(font);
            font = CreateFontIndirectW(&f);
            SelectObject(dc, font);
            GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32 - 1, &mut sz);
        }
        self.width = (sz.cx.min(cap) + 4) / 5 + 32;
        self.height = (sz.cy + 4) / 5 + 18;
        let (width, height) = (self.width * 5, self.height * 5);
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
        SetTextColor(dc, 0xffffff);
        SetBkMode(dc, TRANSPARENT as i32);
        let mut rc = RECT {
            left: 10,
            top: 0,
            right: width - 10,
            bottom: height,
        };
        DrawTextW(
            dc,
            t.as_mut_ptr(),
            -1,
            &mut rc,
            DT_SINGLELINE | DT_NOPREFIX | DT_CENTER | DT_VCENTER | DT_END_ELLIPSIS,
        );
        GdiFlush();
        let bits = std::slice::from_raw_parts(p.cast::<u32>(), (width * height) as usize);
        self.coverage.clear();
        for y in 0..self.height {
            for x in 0..self.width {
                let mut sum = 0;
                for j in 0..5 {
                    let row = y * 5 + j;
                    let shift = ((height / 2 - row) as f32 * 0.123).round() as i32;
                    for k in 0..5 {
                        let col = x * 5 + k - shift;
                        if (0..width).contains(&col) {
                            sum += bits[(row * width + col) as usize] & 255;
                        }
                    }
                }
                self.coverage.push((sum / 25) as u8);
            }
        }
        let stride = self.width as usize;
        self.first = self
            .coverage
            .iter()
            .position(|a| *a > 15)
            .unwrap_or_default() as i32
            / self.width;
        self.last = self
            .coverage
            .iter()
            .rposition(|a| *a > 15)
            .unwrap_or_default() as i32
            / self.width;
        let n = self.coverage.len();
        self.shadow = vec![0; n];
        let offset = (scale.round() as usize).max(1) * stride;
        self.shadow[offset..].copy_from_slice(&self.coverage[..n - offset]);
        let mut tmp = vec![0u8; n];
        for _ in 0..2 {
            for step in [1, stride] {
                for i in step * 2..n - 2 * step {
                    tmp[i] = ((self.shadow[i] as u32 * 6
                        + 4 * (self.shadow[i - step] as u32 + self.shadow[i + step] as u32)
                        + self.shadow[i - 2 * step] as u32
                        + self.shadow[i + 2 * step] as u32
                        + 8)
                        / 16) as u8;
                }
                std::mem::swap(&mut self.shadow, &mut tmp);
            }
        }
        SelectObject(dc, old);
        SelectObject(dc, prev);
        DeleteObject(font);
        DeleteObject(bmp);
        DeleteDC(dc);
    }
    pub fn ink(&self) -> i32 {
        self.last - self.first + 1
    }
    pub fn anchor(&self, scale: f32, bottom: bool) -> f32 {
        let edge = if bottom { 70. } else { 78. };
        edge + (self.height / 2 - if bottom { self.last } else { self.first }) as f32 / scale
    }
    pub unsafe fn draw(&self, s: &Surface, y: f32, small: bool, age: f32, len: f32) {
        let fade = ((len - age) / 0.30).clamp(0., 1.);
        let progress = ((age - 0.25) / (len - 0.45).max(0.15)).clamp(0., 1.);
        let base = (s.width - self.width) / 2;
        for x in 0..self.width {
            let u = x as f32 / self.width as f32;
            let appear = ((age - (u - 0.5).abs() * 0.65) / 0.25).clamp(0., 1.);
            let light = ((progress - u) * 45.).clamp(0., 1.);
            let top =
                ((y + 9. * (1. - appear) - 12. * (1. - fade)) * s.scale) as i32 - self.height / 2;
            let (r, g, b) = if self.requested > 0 {
                (234, 244, 255)
            } else if small {
                (171, 205, 235)
            } else {
                ((244. - 108. * light) as u32, 247, 255)
            };
            for j in 0..self.height {
                let a = self.coverage[(j * self.width + x) as usize];
                let shadow = self.shadow[(j * self.width + x) as usize] as u32;
                if a == 0 && shadow == 0 {
                    continue;
                }
                let a = (a as f32 * fade * appear) as u32;
                if (0..s.height).contains(&(top + j)) && (0..s.width).contains(&(base + x)) {
                    *s.p.add(((top + j) * s.width + base + x) as usize) = (a
                        + ((255 - a) * shadow * 195 / 65025) * (fade * appear * 255.) as u32 / 255)
                        << 24
                        | (r * a / 255) << 16
                        | (g * a / 255) << 8
                        | b * a / 255;
                }
            }
        }
    }
}
