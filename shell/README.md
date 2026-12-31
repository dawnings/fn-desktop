# 0.6 原生电视桌面

x86 的桌面包运行 fn-shell。影视和直播各由自己的 provider 在同包账号下按需启动 surface 子进程。Smithay 合成前台应用的 Wayland 表面，应用不接触 Wayland 目录、KMS、Kodi 私有套接字和用户媒体路径。已接入飞牛影视、飞牛直播、肥牛串流和肥牛游戏厅。肥牛文件管理器在电视上提供共享视频入口，文件关联由独立包注册。

## 构建和运行

编译时需要 x86_64 的 libxkbcommon.so，默认从已有 OrbStack 开发容器复制，也可通过 FN_COMPOSITOR_LIBS 指定所在目录。准备好现有 Kodi 21.3 构建目录、Zig、fnpack、Rust 的 x86_64-unknown-linux-musl 与 x86_64-unknown-linux-gnu 目标。桌面和影视两个仓库保持同级。影视 UI 依赖本目录的绘图库。请先恢复 0.1.6 的 staged 壁纸，否则缺少的预设将使用内置山景。桌面仓库根目录执行

```sh
bash scripts/package.sh x86_64/generic
(cd ../飞牛影视 && bash scripts/build.sh x86_64/generic && bash scripts/package.sh x86_64/generic)
bash scripts/test-package.sh x86_64/generic
```

联调脚本只适用于已准备好的专用测试容器，会启动并在退出时停止它。FPK 默认未签名，限本地调试。先安装桌面，再装影视和直播。三个包均以普通应用账号运行。需要 glibc、Wayland、可用中文字体和 Kodi 依赖。桌面包 etc/wayland 文件可写已有会话的绝对套接字路径。使用已授权的专用 kiosk 会话，外层合成器只看到一个 Smithay 窗口。当前没有实现 fnOS 登录席位、显示器接管或 HDMI 自动设置。

设置中选择壁纸后按确定，偏好写入桌面的 var/wallpaper。左右切换影片，上下切换媒体库。详情上下翻阅简介。剧集每页 30 集，越过边界自动翻页。直播列表按上下选择，左右翻页。管理页导入 M3U，播放时使用上一台和下一台。返回停止播放并恢复应用，主页收起当前应用。

## 飞牛影视按需访问

x86 登录只保留内存会话。打开应用后请求可访问的媒体库和当前页，按 Movie 和 Season 过滤，每页 7 张卡片。季卡需要从上级剧条目补充标题与简介。仅为当前页取海报，并按焦点获取背景。进入详情时读取对应条目。进入选集后才读取该季的单集，按集号排序，每屏 30 集。播放时再解析原片。切换库和跨页会替换允许播放的条目集合。图片可命中磁盘缓存，媒体元数据在本次浏览中复用。旧版 ARM 仍使用整库目录。

## 通道与限制

- src/native.rs 的同 UID 套接字只位于私有运行目录。管理端的方向、返回和确认键经本地数据报交给 Slint。播放器命令仍由控制器串行化。原片按 ID 重新解析并检查共享根目录和文件大小。
- shell/src/host.rs 双向校验应用账号后通过既有 provider 通道请求 surface。服务端启动固定程序，用全双工套接字接管子进程的标准输入输出。消息是大端 u32 长度加 JSON 或明确长度的数据。媒体目录按应用隔离。封面和剧照按需读取，播放只接受已交付的条目 ID。界面进程在对端关闭后退出。服务端等待同账号子进程，并配置父进程死亡通知。
- 桌面先校验账号，再通过 SCM_RIGHTS 交付单个已连接的 Wayland FD。应用使用 WAYLAND_SOCKET 提交缓冲区。业务通道不再传输 RGB 界面帧。当前 Slint 走 wl_shm，Smithay 使用嵌套 GLES，仍有内存与合成开销。未验证 4K、HDR、DMA-BUF 或硬件直出。
- 控制器接口及启动器仍为过渡实现。完整前台撤销、首帧确认和跨账号进程回收证明尚未接齐。ARM 架构保持原样。

## 注册与浮层

在桌面包 etc/apps.d 中放置 JSON 文件。内置影视和直播可以覆盖 mode。其它第三方应用需提供匹配的普通账号 fn-desktop-ID 与抽象套接字 fn-desktop.v1.ID。注册文件不能指定可执行文件。下面的配置用于联调，发行包默认影视和直播均为普通全屏。

```json
{"id":"live","name":"飞牛直播","mode":"exclusive"}
```

| mode | 系统浮层 | 当前嵌套后端 |
| --- | --- | --- |
| fullscreen（默认） | 允许，已实现音量条 | 合成显示 |
| exclusive | 禁止 | 独占焦点，合成显示 |
| lease | 禁止 | 请求硬件租用，当前回退至独占焦点，不授予 DRM FD |

应用切换到 Kodi 播放时继承所属应用的策略。Home 保留给桌面。音量值仍可调整。桌面不会清除应用自行绘制的字幕和菜单。Kodi 的音量和通知对话框在 x86 运行目录中禁用。

第三方应用可额外设 `"nativeInput":true`，将键盘交给 Wayland 前台。启动端读取长度前缀 JSON 消息（op 为 wayland、version 为 2），再接收带有一个文件描述符的 W 字节。原生输入模式只保留连接表示会话存活，启动端应监控断开并回收进程。默认模式还要接收目录和按键，按 shell/src/lib.rs 的 drive 协议回复。手柄、相对指针和实际游戏运行仍待验证。

## 独立渲染检查

```sh
cargo test --locked --manifest-path shell/Cargo.toml
cargo run --locked --manifest-path shell/Cargo.toml --bin fn-shell -- /tmp/home.png
```

未设置 FN_NATIVE 时使用预览模式。FN_APP_SNAPSHOT 指向展示用 api/apps 数组，FN_SELECTED 指定初始焦点。FN_WALLPAPER 指定预览 PNG，FN_SOLID=1 使用实色。FN_FONT 可指定桌面字体。预览模式不能启动应用。
