use super::*;
pub static STYLE: AtomicI32 = AtomicI32::new(0);
pub fn label() -> &'static str {
    match STYLE.load(Ordering::Relaxed) {
        1 => "经典斜体",
        2 => crate::edition::LABEL,
        _ => "Noto 多语种",
    }
}
pub unsafe fn load() -> usize {
    let mut n = 0;
    let Some(dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("fonts")))
    else {
        return 0;
    };
    if let Ok(files) = fs::read_dir(dir) {
        for item in files.flatten() {
            let path = item.path();
            if !matches!(
                path.extension().and_then(|x| x.to_str()),
                Some("ttf" | "otf")
            ) {
                continue;
            }
            let p = w(&path.to_string_lossy());
            if AddFontResourceExW(p.as_ptr(), FR_PRIVATE, null()) > 0 {
                n += 1
            }
        }
    }
    n
}
pub fn choose(s: &str, small: bool, classic: &'static str) -> &'static str {
    let style = STYLE.load(Ordering::Relaxed);
    if style == 1 {
        return classic;
    }
    if style == 2 && !small {
        if let Some(name) = crate::edition::face(s) {
            return name;
        }
    }
    for c in s.chars() {
        let name = match c as u32 {
            0x530..=0x58f => "Noto Sans Armenian",
            0x590..=0x5ff => "Noto Sans Hebrew",
            0x600..=0x6ff | 0x750..=0x77f | 0x8a0..=0x8ff => "Noto Sans Arabic",
            0x700..=0x74f => "Noto Sans Syriac",
            0x780..=0x7bf => "Noto Sans Thaana",
            0x7c0..=0x7ff => "Noto Sans NKo",
            0x900..=0x97f => "Noto Sans Devanagari",
            0x980..=0x9ff => "Noto Sans Bengali",
            0xa00..=0xa7f => "Noto Sans Gurmukhi",
            0xa80..=0xaff => "Noto Sans Gujarati",
            0xb00..=0xb7f => "Noto Sans Oriya",
            0xb80..=0xbff => "Noto Sans Tamil",
            0xc00..=0xc7f => "Noto Sans Telugu",
            0xc80..=0xcff => "Noto Sans Kannada",
            0xd00..=0xd7f => "Noto Sans Malayalam",
            0xd80..=0xdff => "Noto Sans Sinhala",
            0xe00..=0xe7f => "Noto Sans Thai",
            0xe80..=0xeff => "Noto Sans Lao",
            0xf00..=0xfff => "Noto Serif Tibetan",
            0x1000..=0x109f => "Noto Sans Myanmar",
            0x10a0..=0x10ff => "Noto Sans Georgian",
            0x1200..=0x139f => "Noto Sans Ethiopic",
            0x13a0..=0x13ff => "Noto Sans Cherokee",
            0x1400..=0x167f => "Noto Sans CanAborig",
            0x1780..=0x17ff => "Noto Sans Khmer",
            0x1800..=0x18af => "Noto Sans Mongolian",
            0x1c50..=0x1c7f => "Noto Sans Ol Chiki",
            0x2d30..=0x2d7f => "Noto Sans Tifinagh",
            0xa000..=0xa4cf => "Noto Sans Yi",
            0xa500..=0xa63f => "Noto Sans Vai",
            0xa980..=0xa9df => "Noto Sans Javanese",
            0x1100..=0x11ff
            | 0x2e80..=0x9fff
            | 0xac00..=0xd7af
            | 0xf900..=0xfaff
            | 0xff00..=0xffef
            | 0x20000..=0x3134f => "Noto Sans CJK SC",
            _ => continue,
        };
        return name;
    }
    "Noto Sans"
}
