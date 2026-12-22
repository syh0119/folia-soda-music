# 汽水音乐 · Folia 模组

把本机音乐库接入 Folia 当在线音源：搜索、播放（含无损）、逐字歌词、无限续播。

> Folia 0.7.22 起已内置汽水音乐（扫码登录、仅标准音质）；本模组更适合已开通汽水 VIP、要听 VIP 歌曲并选择更高音质档位的用户。

## 起源

原理来自我的另一个项目 [luna-export](https://github.com/syh0119/luna-export) 的 **PC 端**部分 ——
那套工具直接从汽水音乐 PC 客户端取登录态、读本地播放队列、解密音频与歌词。

本模组把同一套原理搬进了 Folia：出口从「导出成文件」变成「实时播给 Folia」。

## 前置条件

- **Folia 0.8.0 或以上**（需要宿主支持 **Folium 2 音源架构**（`folium.sources`），
  以及 `api.storage.paths` 来拿数据/缓存目录；更早的版本模组会拒绝启动并说明原因）
- 装好并登录 **汽水音乐桌面客户端**（支持 Windows / macOS）

模组要用客户端的登录态和签名模块 —— 这两样都不随模组分发，会从你的客户端安装目录自动探测，装过并跑过一次就能找到。

## 安装

1. Folia → **设置 → 实验室** → 打开「模组系统」
2. 把 `soda-music` 文件夹拷到 Folia 模组目录（Windows 为 `%APPDATA%\Folia\mods\`，macOS 为 `~/Library/Application Support/Folia/mods/`）
3. 模组面板里启用「汽水音乐」→ 弹窗点确认

等几秒。它会自己完成：起服务 → 同步登录态 → 拉曲库 → 把书库的 **Navidrome（NAVI）页签**指到本机。

> NAVI 页签没出现就重启一次 Folia。

## 更新记录

- **2.4.0** 新增 **macOS 桌面端支持**并加固嵌入模式隔离（感谢 [@leo6653](https://github.com/leo6653) 贡献的 [PR #2](https://github.com/syh0119/folia-soda-music/pull/2) 与 macOS arm64 实机验证，以及 [@songguowei](https://github.com/songguowei) 在 [#1](https://github.com/syh0119/folia-soda-music/issues/1) 的反馈）：
  - **macOS 登录态提取**：读取应用沙盒容器 `~/Library/Containers/com.soda.music/Data/Library/Application Support/SodaMusic/Cookies`（并兼容非沙盒 `~/Library/Application Support/SodaMusic` 与 `Network/Cookies`），连带拷贝 SQLite `-wal`/`-shm` 日志防止漏读新登录态；如遇 Keychain `v10`/`v11`/`v20` 加密 Cookie 会给出明确提示。
  - **macOS 原生模块探测**：支持 `/Applications` 与 `~/Applications` 下的 `汽水音乐.app` / `SodaMusic.app` / `Soda Music.app`，自动识别 `app-arm64.asar.unpacked`、`app-x64.asar.unpacked` 与 `app.asar.unpacked`；macOS 无需 `metasecml.dll`，并在宿主与客户端跨架构（x64 / arm64）混装时给出明确报错提示。
  - **请求平台标识自洽**：macOS 下请求统一传 `device_platform=mac`、`device_type=Mac` 及对应系统 `os_version`，解决 `/luna/pc/track_v2` 返回 HTTP 200 空响应无法播放的问题，并同步对齐设备注册参数。
  - **嵌入模式环境变量隔离加固**：严格落实嵌入模式禁读环境变量规范，移除顶层 `process.env.APPDATA` 覆盖风险，嵌入启动时重置运行配置；旧版 `luna_export` 目录清理限定仅在 Windows 运行，并补全双端安装与提示文案。

- **2.3.9** 迁到 **Folium 2 音源架构**：清单从 `"folium": 1` 改成 `"folium": 2` 并声明 `sources`
  （音源 id `soda`），client 用 `folium.sources.register` 注册正式音源，能力为
  `search@1` / `songs@1` / `playback.audio@1` / `lyrics@1`。
  为什么要做：Folium 1 时代的 `omni.providers` 是**实验接口**，而且它给歌曲分配的 ref 是模组自造的
  （`online:<providerId>:<mediaId>`），宿主根本不认 —— 宿主现在只认**自己铸造的 ref**（`song-<base36>`），
  `folium.playback.enqueue` 收到自造 ref 会直接抛 `song-ref-required`，无限续播根本没法把歌塞进队列。
  Folium 2 的音源有正式契约，ref 由宿主铸：无限续播改用 `folium.omni.resolveSongs([{ source, id }])`
  按（音源 + 我们的曲目 id）解析出带 ref 的歌曲 DTO 再 enqueue，解析不出来就跳过那一首。
  清单同时删掉实验接口 `omni.providers` 与 `net.fetch` / `filesystem.data` 权限（Folium 2 音源模组自动豁免），
  `folia` 下界提到 `>=0.8.0`，并补上 `repository` / `bugs`。
  **书库的「Navidrome（NAVI）」页签照旧提供** —— 两条通道连的是同一个本机服务，互不影响。

- **2.3.8** 修「**明明是 VIP，插到 Folia 里却只播试听**」。根因是汽水 PC 链路在登录态失效时被**静默降级成游客**（不报错，直接把 `video_id` 换成试听 vid），那些 30~60 秒片段被写进缓存后，即使登录态恢复也永远命中坏缓存。现在：① 识别服务端下发的试听 vid 并自动重新同步登录态；② 缓存命中时用容器真实时长比对官方时长，可疑缓存重新问一次服务端，确认是降级期遗留就丢弃重取；③ 判定一律绕过 60 秒 memo，避免读到降级期的旧结果；④ 新增 `/api/vipcheck` 会员体检接口。另修 Folia 0.8.x 兼容性：清单的 `folia` 范围由 `>=0.7.20 <0.8.0` 放宽为 `>=0.7.21`（旧写法在 Folia 0.8 上会被判「版本声明已过期」而拒绝加载），并把 `section.params` / `api.lifecycle.onDeactivate` 换成新接口名 `section.settings` / `api.onDispose`（最低宿主版本相应提到 0.7.21）。
- **2.3.7** 说明定位：Folia 0.7.22 起内置汽水（扫码、仅标准音质），本模组面向「有汽水 VIP、要听 VIP 曲目并选更高音质档位」的用户。
- **2.3.6** 「识别试听片段」开关改到**设置分区的「播放」组**（宿主侧保存并同步给服务端）；2.3.5 里它只做在独立设置网页上，模组面板里看不到。
- **2.3.5** 试听识别改为**可选开关**（模组面板「播放选项」，默认关闭）：开启后按 mvhd/STREAMINFO 真实时长与文件体积判定 30~60 秒试听档，命中记入 `_trial.json`、歌名加「（试听）」、续播跳过，整批都是试听时兜底放行；关闭则完全不干预。
- **2.3.3** 修「播放错误 / 自动停止」：无损单曲 30–60 MB 以前要整首下完才吐第一个字节，现在**边下边解密边发**（MP4 逐样本 AES-128-CTR，moov 在样本之前时可用；头/标签与整首解密结果逐字节一致；不适合的自动回退整首）；同时按宿主队列预取下一首、同一首并发只下一次、track_v2 结果缓存 60 秒；启动时若「当前音源」被宿主对齐成汽水会提示切回网易云。歌词改为轻量取。
- **2.3.2** 按审查意见收紧：嵌入模式忽略 `HOST`/`PORT`/`SUB_PASS`/`SODA_NATIVE_DIR`，日志不再打印密钥与令牌，`reg`/`powershell` 走系统全路径，临时 Cookies 副本异常路径也清理，令牌只发给回环地址；歌单广场改为翻页拉取，不再固定 10 个；歌词改为轻量取（不再为一段歌词解密整首歌），修掉重启后第一首显示上次歌词。
- **2.3.1** 修掉续播歌曲的封面空白；调试日志改为默认关闭。
- **2.3.0** 无限续播改为跟着当前歌单走，不再一律吃通用推荐流。
- **2.2.1** 修掉启动竞态：服务起来了但 Navidrome 页签连不上。
- **2.2.0** 安全整改（接口鉴权、随机密钥、登录态加密落盘、原生模块移出主进程）。

<details>
<summary>几个实测踩出来的坑（开发向，可不看）</summary>

- **宿主内部 id ≠ 汽水曲目 id。** 宿主的 `currentSong.id` 是**负数**（如 `-7492310190520961000`），
  和 Subsonic 的纯数字 id 不是一回事；拿它去反查一律落空，所以只认纯数字、优先取 `sourceRef.mediaId`。
- **续播为什么只能「反查」**：书库走标准 Navidrome 通道，模组界面代码不在那条路上，拿不到「用户点了哪个歌单」，
  只能用 `currentSong` 反查。所以**必须从歌单开始播**才生效。
- **`HTTP://` 用大写**：宿主预取会把 `http:` 封面地址盲目改写成 `https:`（而本机服务只有 HTTP），
  大写 scheme 能让改写跳过，Chromium 照常按 http 加载。
- **`/luna/playlist/feed/media` 走不通**（只回游标不回内容，已放弃）；`/luna/track/related`
  没有游标，翻页靠 `played_media` + 换种子，不传产量腰斩。
- 排查看 `diag.json`：设环境变量 `SODA_DIAG=1` 后重启 Folia 才会写。
- **汽水会「静默降级」**：登录态失效时 PC 链路**不报错**，只是把 `track_player.video_model.video_id`
  换成 `track.preview.vid`（试听 vid），于是所有档位的 URL 都指向 30~60 秒片段。
  判据是 `video_id === preview.vid`，会员等级在 `track.check_context` 里的 `vip` 字段（`svip`/`vip`）。
  对照实验：不带 cookie 请求必然降级，带 cookie 则给正片 —— 与 `queue_type`/`scene_name` 无关。
- **坏缓存会「自我延续」**：降级期取到的片段被写进缓存，之后即使登录态恢复也永远命中它。
  缓存本身没有「当时是不是降级」的标记，只能靠**重新问一次服务端**来判断。
  注意这里必须绕过 60 秒 memo —— memo 里存的可能就是降级期那次的结果。

</details>

## 怎么用

**两条通道，随便挑一条：**

- **首页音源切换器里的「汽水音乐」**（Folium 2 音源）：直接搜歌、播歌、看逐字歌词。
- **书库的 Navidrome（NAVI）页签**：歌单、专辑、歌手、收藏、随机播放都在里面，搜索也能搜到，
  播放支持无损，歌词是逐字点亮的。

两条通道连的是同一个本机服务；把音源切换器切回网易云之类的音源，NAVI 页签也不会消失。

**密码不用手填**：内建服务的密码是首次运行时随机生成、存在数据目录 `auth.json` 里的一串密钥，
模组会自动把它写进 Navidrome 页签的配置。想看具体值：数据目录里的 `auth.json`（日志与对外 URL 里都不再打印密钥和令牌）。

## 无限续播（可选）

命令面板执行「**开启无限续播**」—— 播放到队列倒数第二首时自动续上（每次 60 首、不重复），不用切音源；想关就执行「关闭无限续播」。开关存在模组数据目录里，重启 Folia 后自动恢复。

续播**跟着当前歌单走**：反查正在播的那首歌属于哪个歌单，优先续那个歌单里还没播过的歌；歌单自带的曲目给完了，再用它的歌当种子拉同风格，之后才落回通用推荐流。所以要**从歌单开始播**才生效（从搜索或「推荐流」接着播的歌本来就不在任何歌单里）。想知道当前歌被认成了哪个歌单，执行「无限续播状态」看最后一行。

## 出问题怎么办

| 现象 | 处理 |
|---|---|
| 提示找不到原生模块 | 客户端没跑过。启动一次客户端，再重载模组 |
| 提示登录态同步失败 | 客户端还开着 —— 先完全退出，再执行「同步汽水客户端登录态」 |
| 歌单 / 搜索为空 | 依次执行「同步汽水客户端登录态」→「刷新汽水曲库目录」 |
| NAVI 页签不出现 | 重启 Folia |
| 端口 4533 被占用 | 关掉之前单独跑过的音源服务 |
| 提示宿主没有 `api.storage.paths`，或模组拒绝加载 | Folia 版本低于 0.8.0（需要 Folium 2 音源架构），升级 Folia |
| 续播没跟上歌单 / 封面不对 | 设环境变量 `SODA_DIAG=1` 后重启 Folia，看 `mods-data\soda-music\files\diag.json`（默认关闭，排查时开） |

模组面板里展开「汽水音乐」，下面有几个命令：同步登录态、刷新曲库、无限续播开关、锁定帧率、诊断卡顿。

## 数据放在哪

| 内容 | 位置 |
|---|---|
| 要保留的（设备身份、服务密钥、开关状态） | `<Folia userData>\mods-data\soda-music\files` |
| 可重建的缓存（解密音频、歌词、封面） | `<Folia userData>\mods-cache\soda-music`（可在模组面板清空） |

登录态不再明文落盘：用宿主 Electron 的 `safeStorage` 加密后写入数据目录；拿不到加密能力时只留在内存里。

旧版本的 `%APPDATA%\luna_export\soda` 会在首次启动时迁移设备身份后删掉。

## 这个模组动了什么（申报）

模组市场要求申报「模组会做的、超出普通读取之外的事」。这个模组做了这些：

| 动作 | 用途 | 说明 |
|---|---|---|
| 本机 HTTP 服务（默认 `127.0.0.1:4533`） | 给宿主当 Navidrome/Subsonic 音源 | 只监听回环地址；只接受 `Host` 为 `127.0.0.1/localhost` 且端口匹配的请求；不发任何 CORS 头 |
| 随机密钥鉴权 | `/rest/*`（数据面） | 首次运行生成、存在数据目录 `auth.json`（0600）；不再是固定口令 |
| 每次启动随机的令牌 | `/api/*` 与设置页（控制面） | 只经 rpc 交给本模组自己的 client，不落盘、不进对外 URL |
| 加载汽水客户端自带的原生模块 | 请求签名 / 设备序列号 / 解 spade 密钥 | Windows 为 `bdms.node` / `device.node` / `metasecml.dll`，macOS 为 `bdms.node` / `device.node`（无需 `metasecml.dll`），**不随模组分发**；**在独立子进程里加载**（`native-host.cjs`），不进宿主主进程、也不改主进程的 `PATH` / 工作目录 |
| PowerShell（仅 Windows） | 调 DPAPI 解开 Chromium `Cookies` 的加密主密钥 | 一次性；登录态同步时才会跑；macOS 不调用 |
| `reg query`（仅 Windows） | 客户端启动日志里找不到安装目录时，回退读注册表卸载项来定位 | 只读；macOS 改查 `/Applications` 与 `~/Applications` |
| 联网 | 调 `api.qishui.com` | 用该客户端的 UA；首次会以本机序列号注册一个设备身份（存在数据目录 `device.json`） |
| 写宿主设置 | `navidrome_config` / `navidrome_enabled` / `active_online_provider_id` / `visualizer_frame_rate` / `soda_music_release_hint_v1` | 这是**唯一**会改宿主配置的地方：前三个用于「把书库的 Navidrome 指到本机 / 交还音源」，`visualizer_frame_rate` 是「锁定帧率」功能（和宿主设置页改的是同一个键），最后一个是「只提示一次」的标记。Navidrome 那几项默认只在你还没配过、或本来就指向本机时才写，可在设置里关掉。写进去的密码是本机随机密钥，不是你的任何账号密码 |
| 注册 Folium 2 音源（`sources` 里声明 id `soda`） | 让宿主在音源切换器 / 搜索 / 播放 / 歌词里认出「汽水音乐」 | 正式接口（`folium.sources.register`）；歌曲 ref 由**宿主**铸造，模组不自己造 ref |
| 放行宿主对本机回环地址的媒体请求（`api.media.allow`） | 让宿主能跨域取回环上的音频与封面 | 主机名只写 `127.0.0.1`（`localhost` 不在宿主白名单语法里）；放行 `media` / `xhr` / `image` 三类请求；本机服务本身仍然**不发任何 CORS 头** |
| 读宿主内部 store（`folium.internals`） | 「锁定帧率」功能要写宿主的视觉器帧率设置 | 非公开接口（已在 `mod.json` 里声明 `folia` 版本范围）。**没有公开等价接口**（上游 `folium.visualizer` 只有渲染质量/模式/背景等，没有帧率），所以这一处仍保留；找不到宿主环境时退回写 `visualizer_frame_rate` 键。无限续播等其它地方已全部改用公开接口 |

权限声明：`playback.control`（往播放队列追加歌曲）。
Folium 2 的音源模组自动豁免 `net.fetch`（调本机服务与汽水接口）和 `filesystem.data`（数据/缓存目录），
所以清单里不再单独声明这两项。

## 许可

MIT
