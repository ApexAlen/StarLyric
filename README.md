<div align="center">

# 星涟歌词 · StarLyric

**把正在唱的原文、中文译文和下一句，放在 Windows 任务栏上方。**

[![版本 0.8.4](https://img.shields.io/badge/Release-v0.8.4-67E2E5?style=flat-square)](https://github.com/ApexAlen/StarLyric/releases/tag/v0.8.4)
![Windows 10 和 11 x64](https://img.shields.io/badge/Windows-10%20%2F%2011%20x64-2878C8?style=flat-square)
![Rust](https://img.shields.io/badge/Rust-2021-555C70?style=flat-square)
[![源码公开，限非商业使用](https://img.shields.io/badge/Source%20Available-Noncommercial-8268CA?style=flat-square)](LICENSE)

![任务栏浮层效果：当前歌词逐字高亮，译文紧随其下，底部显示下一句和左右展开的频谱](docs/overlay.png)

**[下载 Windows x64 安装包 · 约 13.1 MB](https://github.com/ApexAlen/StarLyric/releases/download/v0.8.4/StarLyric-0.8.4-public-Setup.exe)**　 ·　[版本说明](https://github.com/ApexAlen/StarLyric/releases/tag/v0.8.4)　 ·　[校验文件](https://github.com/ApexAlen/StarLyric/releases/download/v0.8.4/SHA256SUMS.txt)　 ·　[公开版源码](https://github.com/ApexAlen/StarLyric/releases/download/v0.8.4/StarLyric-0.8.4-Source.zip)

</div>

> [!IMPORTANT]
> **下载前请阅读[自定义许可协议 2.0](LICENSE)。** 源码公开，限符合条件的非商业使用者。Anthropic、Claude 及 Claude Code 用户和第四条列明的其他主体不获授权。修改与再分发须遵守完整协议。

## 三步开始听歌

1. **安装并预览。** 运行安装包，打开「星涟歌词」，点「预览动效」查看效果。再次点击结束演示。
2. **播放一首歌。** 星涟通过 Windows 系统媒体传输控件（SMTC）跟随播放、暂停和切歌。无需打开播放器自带的桌面歌词。多个播放器同时运行时，点「来源」指定其中一个。
3. **选择歌词来源。** 有本地 LRC 可以直接使用。需要联网匹配时，按下表开启对应选项。

| 正在用的播放器 | 在「歌词同步」中选择 |
| --- | --- |
| QQ 音乐 | 开启「QQ 歌词」。首次确认后记住选择，QQ 会话的歌名不会发送给网易云或 LRCLIB。 |
| 网易云音乐、汽水音乐、酷我、酷狗等 | 按需开启「网易云」或「LRCLIB」。播放器需向 Windows 提供曲名和进度。 |
| 仅使用本地歌词 | 点「打开歌词目录」，放入同名 `.lrc` 文件，再点「重新匹配」。可关闭全部在线来源。 |

<p align="center">
  <img src="docs/control.png" width="660" alt="星涟歌词设置窗口，包含声音与显示、浮层位置和歌词同步三个区域">
</p>

## 调整桌面效果

| 想要的效果 | 操作 |
| --- | --- |
| 原文和译文一起看 | 译文紧贴原文，下方预览下一句。没有译文时自动显示两行。点「字体」可切换内置 Noto 与经典斜体。 |
| 放在副屏或超宽屏 | 点「切换显示器」选屏幕。「分辨率」提供自动适配和 10 种预设，含 3440×1440。只调整浮层比例，不修改系统分辨率。 |
| 微调位置与节奏 | 步长可选 1、10、100 像素。歌词提前或延后每次调整 100 毫秒。「位置复位」也会清除时间偏移。 |
| 游戏时保留歌词 | 开启「全屏覆盖」，优先使用无边框全屏。浮层支持鼠标穿透，独占全屏和受保护画面可能无法显示。 |
| 让频谱跟随声音 | 频谱跟随默认输出设备，包含其他应用的声音。麦克风律动每次启动默认关闭，手动开启后在本机分析，不保存录音。 |

浮层默认贴合任务栏上沿，目标帧率为 60 FPS。实际流畅度取决于显示器刷新率和系统负载。

## 常见问题

<details>
<summary><strong>为什么只显示歌名和歌手？</strong></summary>

看到曲名说明已收到媒体信息。同步显示还需要匹配带时间戳的歌词。先检查对应的在线来源是否已开启。暂时无结果时，程序会自动重试，最多 6 次，间隔从 2 秒逐步延长到 15 秒。点击「重新匹配」可重新开始。

仍未匹配时，可以放入本地 LRC。在线曲库的版本、时长和译文可能与播放器不同。

</details>

<details>
<summary><strong>如何导入本地歌词和独立译文？</strong></summary>

在 `%LOCALAPPDATA%\StarLyric\Lyrics` 放入 `歌名.lrc`、`歌手 - 歌名.lrc` 或 `歌名 - 歌手.lrc`。示例文件如下。

```text
Lyrics/
├── 示例曲.lrc
└── 示例曲.zh.lrc
```

独立译文按最近时间戳对齐，容差 450 毫秒。也可在同一文件中使用相同时间戳，或将中文译文写在外文下一行。星涟只展示已有译文，不自动翻译。

支持 UTF-8、UTF-16 LE/BE、GB18030/GBK、增强型 LRC 逐字标签和 `[mm:ss:xx]` 百分秒时间戳。普通 LRC 按行时长估算逐字高亮。

</details>

<details>
<summary><strong>提示「已与播放器断开连接」怎么办？</strong></summary>

确认播放器开启了系统媒体控制，并检查「来源」是否选对。播放器退出或关闭 SMTC 后，浮层会清空旧歌词并保留连接提示。恢复媒体会话并播放后会自动重连。

</details>

<details>
<summary><strong>怎样退出、更新或开机启动？</strong></summary>

关闭设置窗口后程序驻留托盘。左键托盘图标打开设置，右键选择「退出程序」。开启「开机启动」后，登录 Windows 时静默启动。

覆盖安装会保留设置和歌词。卸载后数据仍留在 `%LOCALAPPDATA%\StarLyric`。内置 Noto 字体仅供应用使用，不注册到系统。

</details>

## 构建与贡献

[使用指南](Guide.txt) · [更新记录](CHANGELOG.md) · [反馈问题](https://github.com/ApexAlen/StarLyric/issues) · [贡献规范](CONTRIBUTING.md)

<details>
<summary><strong>在 Windows x64 上从源码构建</strong></summary>

准备 Rust GNU x64 工具链与 NSIS 3 Unicode，将 `makensis` 加入 PATH。在仓库根目录执行以下命令。

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
cargo +stable-x86_64-pc-windows-gnu test --release --locked
cargo +stable-x86_64-pc-windows-gnu build --release --locked
makensis setup.nsi
```

直接运行开发版时，将 `fonts` 目录复制到生成的 `StarLyric.exe` 同一目录。依赖版本见 [Cargo.lock](Cargo.lock)。

`star.obj` 为 Windows 图标资源，可通过 PowerShell 运行 `icon.ps1`，接着使用 Windows SDK 的 `rc.exe icon.rc` 和 `cvtres.exe /MACHINE:X64 /OUT:star.obj icon.res` 重新生成。

</details>

## 使用许可

使用、修改或分发前请阅读 [非商业使用与特定主体排除许可协议 2.0](LICENSE)。本项目源码公开，禁止未经授权的商业用途。Anthropic 及协议第四条列明的关联机构、个人与用户不获授权，包括以私人身份使用的人员和 Claude、Claude Code 用户。禁止将本项目受保护内容提交给协议列明的模型、爬虫或自动化系统处理。修改与各级再分发须遵守完整许可，保留版权和第三方声明，标明修改者、日期及主要变更。完整条件见 [LICENSE](LICENSE)，第三方内容见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

Copyright (c) 2026 YS June
