Unicode true
!include "MUI2.nsh"
!define MUI_ICON "star.ico"
!define MUI_UNICON "star.ico"
!ifdef TEST
!define PANEL "StarLyricTest04"
!else
!define PANEL "星涟歌词 · 设置"
!endif
!macro CloseRunning
 retry:
 FindWindow $0 "StarLyricPanel" "${PANEL}"
 StrCmp $0 0 done
 GetDlgItem $1 $0 14
 StrCmp $1 0 stalled
 SendMessage $0 0x111 14 $1 /TIMEOUT=1500
 StrCpy $2 60
 waitclose:
 Sleep 100
 FindWindow $0 "StarLyricPanel" "${PANEL}"
 StrCmp $0 0 closed
 IntOp $2 $2 - 1
 IntCmp $2 0 stalled stalled waitclose
 stalled:
 MessageBox MB_RETRYCANCEL "旧版尚未退出。请关闭弹窗或手动退出后重试。" /SD IDCANCEL IDRETRY retry
 Abort
 closed:
 Sleep 300
 done:
!macroend
Name "星涟歌词 0.8.4"
OutFile "StarLyric-Setup.exe"
InstallDir "$LOCALAPPDATA\Programs\StarLyric"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!define MUI_WELCOMEPAGE_TEXT "源码公开，限非商业使用。未经书面授权禁止商用。Anthropic、Claude 和 Claude Code 用户及协议第四条列明的其他主体不获授权。修改与再分发须继承完整许可。请先阅读下一页的许可协议。"
!insertmacro MUI_PAGE_WELCOME
!define MUI_LICENSEPAGE_CHECKBOX
!insertmacro MUI_PAGE_LICENSE "LICENSE"
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_RUN "$INSTDIR\StarLyric.exe"
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "SimpChinese"
!define REGKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\StarLyric"
Section
 !insertmacro CloseRunning
 SetOutPath "$INSTDIR"
 File "target\release\StarLyric.exe"
 File "Guide.txt"
 File "LICENSE"
 File "THIRD_PARTY_NOTICES.md"
 SetOutPath "$INSTDIR\licenses"
 File "licenses\*.*"
 SetOutPath "$INSTDIR\fonts"
 File "fonts\*.*"
 SetOutPath "$INSTDIR"
 WriteUninstaller "$INSTDIR\Uninstall.exe"
!ifndef TEST
 CreateShortcut "$DESKTOP\星涟歌词.lnk" "$INSTDIR\StarLyric.exe"
 CreateShortcut "$SMPROGRAMS\星涟歌词.lnk" "$INSTDIR\StarLyric.exe"
 CreateShortcut "$SMPROGRAMS\星涟歌词使用说明.lnk" "$INSTDIR\Guide.txt"
 WriteRegStr HKCU "${REGKEY}" "DisplayName" "星涟歌词"
 WriteRegStr HKCU "${REGKEY}" "DisplayVersion" "0.8.4"
 WriteRegStr HKCU "${REGKEY}" "DisplayIcon" "$INSTDIR\StarLyric.exe"
 WriteRegStr HKCU "${REGKEY}" "UninstallString" '$\"$INSTDIR\Uninstall.exe$\"'
!endif
SectionEnd
Section "Uninstall"
 !insertmacro CloseRunning
 Delete "$INSTDIR\StarLyric.exe"
 Delete "$INSTDIR\Guide.txt"
 Delete "$INSTDIR\LICENSE"
 Delete "$INSTDIR\THIRD_PARTY_NOTICES.md"
 Delete "$INSTDIR\licenses\Apache-2.0.txt"
 Delete "$INSTDIR\licenses\autocfg-1.5.2-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\autocfg-1.5.2-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\BSD-2-Clause.txt"
 Delete "$INSTDIR\licenses\CC-BY-SA-4.0.txt"
 Delete "$INSTDIR\licenses\COPYING.RUNTIME"
 Delete "$INSTDIR\licenses\COPYING3"
 Delete "$INSTDIR\licenses\COPYRIGHT-library.html"
 Delete "$INSTDIR\licenses\GCC-exception-3.1.txt"
 Delete "$INSTDIR\licenses\GPL-2.0-only.txt"
 Delete "$INSTDIR\licenses\GPL-3.0-or-later.txt"
 Delete "$INSTDIR\licenses\ISC.txt"
 Delete "$INSTDIR\licenses\LLVM-exception.txt"
 Delete "$INSTDIR\licenses\MIT.txt"
 Delete "$INSTDIR\licenses\NCSA.txt"
 Delete "$INSTDIR\licenses\NSIS-COPYING.txt"
 Delete "$INSTDIR\licenses\num-complex-0.4.6-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\num-complex-0.4.6-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\num-integer-0.1.47-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\num-integer-0.1.47-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\num-traits-0.2.19-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\num-traits-0.2.19-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\OFL-1.1.txt"
 Delete "$INSTDIR\licenses\primal-check-0.3.4-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\primal-check-0.3.4-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\proc-macro2-1.0.113-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\proc-macro2-1.0.113-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\quote-1.0.47-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\quote-1.0.47-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\rustfft-6.4.1-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\rustfft-6.4.1-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\strength_reduce-0.2.4-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\strength_reduce-0.2.4-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\syn-2.0.119-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\syn-2.0.119-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\transpose-0.2.3-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\transpose-0.2.3-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\Unicode-3.0.txt"
 Delete "$INSTDIR\licenses\unicode-ident-1.0.27-LICENSE-APACHE.txt"
 Delete "$INSTDIR\licenses\unicode-ident-1.0.27-LICENSE-MIT.txt"
 Delete "$INSTDIR\licenses\unicode-ident-1.0.27-LICENSE-UNICODE.txt"
 Delete "$INSTDIR\licenses\windows_x86_64_gnu-0.52.6-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows_x86_64_gnu-0.52.6-license-mit.txt"
 Delete "$INSTDIR\licenses\windows-0.58.0-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows-0.58.0-license-mit.txt"
 Delete "$INSTDIR\licenses\windows-core-0.58.0-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows-core-0.58.0-license-mit.txt"
 Delete "$INSTDIR\licenses\windows-implement-0.58.0-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows-implement-0.58.0-license-mit.txt"
 Delete "$INSTDIR\licenses\windows-interface-0.58.0-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows-interface-0.58.0-license-mit.txt"
 Delete "$INSTDIR\licenses\windows-result-0.2.0-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows-result-0.2.0-license-mit.txt"
 Delete "$INSTDIR\licenses\windows-strings-0.1.0-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows-strings-0.1.0-license-mit.txt"
 Delete "$INSTDIR\licenses\windows-sys-0.59.0-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows-sys-0.59.0-license-mit.txt"
 Delete "$INSTDIR\licenses\windows-targets-0.52.6-license-apache-2.0.txt"
 Delete "$INSTDIR\licenses\windows-targets-0.52.6-license-mit.txt"
 RMDir "$INSTDIR\licenses" 
 Delete "$INSTDIR\fonts\CJK.otf"
 Delete "$INSTDIR\fonts\NotoSans.ttf"
 Delete "$INSTDIR\fonts\NotoSansArabic.ttf"
 Delete "$INSTDIR\fonts\NotoSansArmenian.ttf"
 Delete "$INSTDIR\fonts\NotoSansBengali.ttf"
 Delete "$INSTDIR\fonts\NotoSansCanadianAboriginal.ttf"
 Delete "$INSTDIR\fonts\NotoSansCherokee.ttf"
 Delete "$INSTDIR\fonts\NotoSansDevanagari.ttf"
 Delete "$INSTDIR\fonts\NotoSansEthiopic.ttf"
 Delete "$INSTDIR\fonts\NotoSansGeorgian.ttf"
 Delete "$INSTDIR\fonts\NotoSansGujarati.ttf"
 Delete "$INSTDIR\fonts\NotoSansGurmukhi.ttf"
 Delete "$INSTDIR\fonts\NotoSansHebrew.ttf"
 Delete "$INSTDIR\fonts\NotoSansJavanese.ttf"
 Delete "$INSTDIR\fonts\NotoSansKannada.ttf"
 Delete "$INSTDIR\fonts\NotoSansKhmer.ttf"
 Delete "$INSTDIR\fonts\NotoSansLao.ttf"
 Delete "$INSTDIR\fonts\NotoSansMalayalam.ttf"
 Delete "$INSTDIR\fonts\NotoSansMongolian.ttf"
 Delete "$INSTDIR\fonts\NotoSansMyanmar.ttf"
 Delete "$INSTDIR\fonts\NotoSansNKo.ttf"
 Delete "$INSTDIR\fonts\NotoSansOlChiki.ttf"
 Delete "$INSTDIR\fonts\NotoSansOriya.ttf"
 Delete "$INSTDIR\fonts\NotoSansSinhala.ttf"
 Delete "$INSTDIR\fonts\NotoSansSymbols2.ttf"
 Delete "$INSTDIR\fonts\NotoSansSyriac.ttf"
 Delete "$INSTDIR\fonts\NotoSansTamil.ttf"
 Delete "$INSTDIR\fonts\NotoSansTelugu.ttf"
 Delete "$INSTDIR\fonts\NotoSansThaana.ttf"
 Delete "$INSTDIR\fonts\NotoSansThai.ttf"
 Delete "$INSTDIR\fonts\NotoSansTifinagh.ttf"
 Delete "$INSTDIR\fonts\NotoSansVai.ttf"
 Delete "$INSTDIR\fonts\NotoSansYi.ttf"
 Delete "$INSTDIR\fonts\NotoSerifTibetan.ttf"
 Delete "$INSTDIR\fonts\OFL-CJK.txt"
 Delete "$INSTDIR\fonts\OFL-Noto.txt"
 RMDir "$INSTDIR\fonts"
 Delete "$INSTDIR\Uninstall.exe"
 RMDir "$INSTDIR"
!ifndef TEST
 Delete "$DESKTOP\星涟歌词.lnk"
 Delete "$SMPROGRAMS\星涟歌词.lnk"
 Delete "$SMPROGRAMS\星涟歌词使用说明.lnk"
 DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "StarLyric"
 DeleteRegKey HKCU "${REGKEY}"
!endif
SectionEnd

