use super::*;
use windows_sys::Win32::System::Registry::*;
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub fn launch_command(path: &std::path::Path) -> String {
    format!("\"{}\" --silent", path.display())
}
pub unsafe fn enabled() -> bool {
    let mut data = [0u16; 1024];
    let mut bytes = 2048;
    RegGetValueW(
        HKEY_CURRENT_USER,
        w(RUN).as_ptr(),
        w("StarLyric").as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        data.as_mut_ptr().cast(),
        &mut bytes,
    ) == 0
        && String::from_utf16_lossy(&data[..(bytes as usize / 2).saturating_sub(1)])
            .ends_with(" --silent")
}
pub unsafe fn change(on: bool) -> bool {
    let key = w(RUN);
    let name = w("StarLyric");
    let result = if on {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let command = w(&launch_command(&exe));
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            REG_SZ,
            command.as_ptr().cast(),
            (command.len() * 2) as u32,
        )
    } else {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
    };
    result == 0 && enabled() == on
}
#[test]
fn quoting() {
    assert_eq!(
        launch_command(std::path::Path::new("folder name/app.exe")),
        r#""folder name/app.exe" --silent"#
    );
}
