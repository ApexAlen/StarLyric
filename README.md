# 星涟歌词 0.8.4

Copyright (c) 2026 YS June

**源码公开，限非商业使用，适用特定主体排除条款。**

## 使用许可

本项目公开源码，适用[非商业使用与特定主体排除许可协议 2.0](LICENSE)。

- 符合授权条件者可进行非商业学习、研究、修改和再分发。未经权利人另行书面许可，禁止商用，包括企业内部商业运营、收费服务及付费集成。
- Anthropic、关联机构、员工、承包商、客户以及第四条列明的其他关系人不获授权，包括以私人身份使用的人员和 Claude、Claude Code 用户。
- 禁止将本项目受保护内容提交给协议列明的模型、爬虫或自动化系统处理。
- 修改和各级再分发须遵守完整许可，保留版权和第三方声明，标明修改者、日期及主要变更。
- 违反许可可能导致授权终止。权利人可依法提起诉讼并请求赔偿。

以上为摘要，完整条件见 [LICENSE](LICENSE)。第三方内容见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。


## 使用与构建

Windows x64，Rust 2021。公开构建只随附 Noto 字体。所有播放器的曲目、歌手、播放状态与进度统一通过 Windows SMTC 媒体会话获取；另使用默认输出设备回环采集、可选麦克风、可选 QQ 音乐歌词查询，以及其他播放器可选的 LRCLIB 及网易云音乐文字查询。参见 Guide.txt。

构建使用 stable-x86_64-pc-windows-gnu 和 NSIS 3 Unicode。在仓库根目录运行 cargo test --release、cargo build --release 和 makensis setup.nsi。直接运行开发版时，将 fonts 目录复制到生成的 StarLyric.exe 同一目录。
star.obj 为 Windows 图标资源，可通过 PowerShell 运行 icon.ps1，接着使用 Windows SDK 的 rc.exe icon.rc 和 cvtres.exe /MACHINE:X64 /OUT:star.obj icon.res 重新生成。

Noto 字体来源为 https://github.com/notofonts/noto-fonts 的 hinted/ttf 和 https://github.com/notofonts/noto-cjk 的 Sans/OTF/SimplifiedChinese。字体许可见 fonts/OFL-Noto.txt、fonts/OFL-CJK.txt。Rust 依赖版本见 Cargo.lock。





## 0.7 变更

2026-12-30 · YS June · 双语模式根据主歌词的可见字高放大译文，缩短原文与译文间距。下一句的字号及位置保持不变。增加 QQ 会话隔离、多歌手查找和按时长匹配。

## 0.8 变更

2026-12-30 · 修复版（基于 YS June 的 0.7） · 媒体会话统一改用 Windows SMTC 事件订阅并外推进度，歌词随播放、暂停、切歌实时刷新；QQ 音乐歌词不再读取本机 COM 歌词对象，改为按歌名、歌手、时长匹配 QQ 歌词接口并抓取同步 LRC；播放器关闭 SMTC 或退出时只解除连接并清空旧歌词，歌词浮层保留并显示断开提示，重连后自动恢复。

## 0.8.1 变更

2026-12-30 · 修复 QQ 歌词译文丢失：QQ 音乐歌词改走桌面端歌词接口，解码并合并原文与中文译文；源接口只返回原文的歌曲也能恢复双语显示。

## 0.8.2 变更

2026-12-30 · 修复 QQ 歌词未匹配：歌手名中的括号别名（如 `Brave Girls (브레이브걸스)`、`周杰伦（Jay Chou）`）不再导致匹配失败，仍按歌名、歌手、时长筛选同步歌词。

## 0.8.3 变更

2026-12-30 · 修复切歌或启动时偶发只显示歌名和歌手：未能匹配到歌词（如 SMTC 曲目时长尚未就绪导致的暂时不匹配、网络超时或空结果）时自动重新查询，共最多 6 次、间隔从 2 秒逐步延长到 15 秒；播放进度仍由 SMTC 事件实时外推，匹配成功后立即显示同步歌词，切歌、手动重新匹配或切换来源时重置重试。

## 0.8.4 变更

2026-12-30 · 歌词解析支持增强型 LRC 的逐字时间标签与 `[mm:ss:xx]` 百分秒时间戳，本地 LRC 支持 UTF-8、UTF-16 LE/BE、GB18030/GBK 编码；SMTC 会话按对象身份选择，播放进度按时长封顶并限制时间戳补偿；WinRT 媒体属性、HTTP 请求增加超时，LRCLIB 查询使用主歌手名；修复字体目录读取异常时可能崩溃的问题。
