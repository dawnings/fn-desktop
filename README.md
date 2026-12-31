# 肥牛桌面

肥牛桌面为运行 fnOS 的 NAS 提供电视启动器、手机遥控和应用切换。x86 版本使用 Rust、Smithay 和 Slint，应用通过自己的 Wayland 连接绘制界面。Kodi 负责播放。

**当前状态** · 社区开发版，需已有 Wayland 会话。嵌套合成器可用于桌面联调。实际 HDMI 输出、硬件解码、4K 性能及 HDR 仍需按设备验证。

## 选择应用

| 项目 | 仓库 | FPK ID | 职责 |
| --- | --- | --- | --- |
| 肥牛桌面 | [fn-desktop](https://github.com/dawnings/fn-desktop) | `fn-desktop` | 单前台、遥控输入、显示与 Kodi 播放 |
| 肥牛影视 | [fn-desktop-cinema](https://github.com/dawnings/fn-desktop-cinema) | `fn-desktop-film` | 按需浏览、选集与本地原片播放 |
| 肥牛直播 | [fn-desktop-live](https://github.com/dawnings/fn-desktop-live) | `fn-desktop-live` | M3U 频道与换台 |
| 肥牛音乐 | [fn-desktop-music](https://github.com/dawnings/fn-desktop-music) | 待定 | 预留项目，暂停开发 |
| 肥牛文件管理器 | [fn-desktop-file-opener](https://github.com/dawnings/fn-desktop-file-opener) | `fn-desktop-open` | 从 fnOS 文件管理器打开媒体 |
| 肥牛串流 | [fn-desktop-moonlight](https://github.com/dawnings/fn-desktop-moonlight) | `fn-desktop-stream` | 发现和配对 Sunshine 主机、启动 Moonlight |
| 肥牛游戏厅 | [fn-desktop-arcade](https://github.com/dawnings/fn-desktop-arcade) | `fn-desktop-arcade` | 平台导航，RetroArch 接入待完成 |
| 肥牛监控 | [fn-desktop-monitor](https://github.com/dawnings/fn-desktop-monitor) | `fn-desktop-monitor` | RTSP 多分屏预览与轮巡 |

先安装桌面，再按需安装各应用的 FPK。桌面管理页提供遥控器与系统设置。影视、直播、串流、游戏厅和监控使用各自的 fnOS 管理入口，网关公共代码在 `sdk/admin/`。应用按普通账号运行。独占模式保留 Home 键，关闭系统浮层。应用注册 ID 和包 ID 与仓库名称分别维护。

## 开发与构建

现有跨仓库引用使用中文目录。将桌面仓库克隆为 `飞牛桌面`，将影视、串流、游戏厅分别克隆为同级的 `飞牛影视`、`飞牛串流`、`飞牛游戏厅`，监控目录为 `肥牛监控`。目录名仅用于兼容构建脚本。

```sh
git clone git@github.com:dawnings/fn-desktop.git 飞牛桌面
cd 飞牛桌面
bash scripts/check.sh
```

完整的 x86 构建使用 macOS 的 sips、Docker 或 OrbStack、Rust 2024、Zig 0.14.1、fnpack、Node.js 和 Python 3。当前合并打包脚本也会构建直播和文件管理器的兼容副本。文件管理器要求已授权的 Trim SDK 0.4.2，详见下节。

```sh
rustup target add x86_64-unknown-linux-musl x86_64-unknown-linux-gnu
bash scripts/build.sh x86_64/generic
bash scripts/package.sh x86_64/generic
```

构建会下载固定版本的 Kodi，并使用专用容器。未签名调试包位于 `dist/x86_64/generic/`。联调时先按影视仓库说明打包影视，再运行 `bash scripts/test-package.sh x86_64/generic`。联调脚本会启动并停止开发容器，勿与其他测试同时使用。

## 依赖与权限

- 文件管理器的合并打包脚本从 `vendor/display-control-community-0.1.6/app/ui/vendor/trimjs-web-app-0.4.2/` 读取 SDK。请在本地提供含 `index.js` 的授权副本。独立仓库支持通过 `FN_TRIM_SDK` 指定目录。
- 管理网关为 `/app/fn-desktop/`。运行账号必须能连接 Wayland 会话。可在应用配置目录的 `wayland` 文件写入绝对套接字路径。
- 只向桌面授权可信媒体目录。控制器和播放器都需要本机可读路径。不要将账号、签名、配对文件或带凭据的地址写入仓库。
- [Kodi 上游](https://github.com/xbmc/xbmc/tree/a3a448d26b8d560a65655dab2cd122994dc4e146)、[Smithay 示例许可](compositor/LICENSE-Smithay)和[管理端玻璃控件](web/glass/README.md)各自保留上游许可。发布二进制前核对依赖、许可、源码交付和目标机运行库。

## 开发资料

[贡献规范](CONTRIBUTING.md) · [原生桌面与应用注册](shell/README.md) · [应用协议草案](docs/architecture-016/protocol-v1.md) · [输入与文件打开](docs/architecture-016/x86-06.md) · [管理端设计](docs/architecture-016/admin-design.md) · [显示与外设](docs/architecture-016/output-and-devices.md)
