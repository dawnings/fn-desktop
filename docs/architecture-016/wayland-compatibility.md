# Wayland 兼容性路线图

目标是让标准 Linux 应用以普通账号接入电视桌面。先保证前台窗口可用、能操作、可退出，再优化 GPU 路径。本文记录 x86 嵌套后端的起点和后续验收条件。实际支持范围以应用测试记录为准。

## 现有边界

- [合成器](../../compositor/src/main.rs)已接入单输出、共享内存缓冲区、表面树、全屏顶层窗口和键盘焦点。弹窗创建、抓取和重定位仍有空处理函数。注册了全局对象不能证明客户端的完整操作可用。
- [输入实现](../../compositor/src/input.rs)包含 text-input-v3 的焦点、字段类型、提交和有限按键回退。逐项测试后再标记具体工具包兼容。输入、显示模式和硬件授权分开配置。
- [应用注册与启动](../../shell/README.md)通过校验账号的私有通道交付 Wayland FD。普通全屏可显示系统提示。独占和租用请求在合成回退时也禁止系统浮层。应用内菜单、字幕和对话框仍应显示。Home 由桌面保留。
- 一个预连接 FD 只代表一个 Wayland 连接。多进程客户端、视频输出插件或重启后的子进程可能再次连接。优先验证实际连接数。需要时由启动端提供按应用隔离的会话套接字，逐条验证连接归属，统一映射到同一前台授权。撤销时拒绝新连接并回收旧连接。不得把整个桌面运行目录暴露给应用。

## 按依赖顺序补齐

| 阶段 | 工作范围 | 通过条件 |
| --- | --- | --- |
| 1 · 窗口与焦点 | 补全 xdg-shell 的 configure、ack、关闭、父子窗口、xdg_popup 定位、抓取和销毁。检查 wl_subsurface 层级与裁剪。按需支持 xdg-decoration | VLC 菜单不越界，文件选择框和主窗口能正确切换焦点。退出子窗口不丢失主窗口，异常退出能回桌面 |
| 2 · 基础交互 | wl_seat 的键盘、指针、滚轮、光标和按需触摸。验证 zwp_text_input_v3 的 enter、enable、content_type、commit、disable 和 leave | Qt、GTK 各测一个程序。中文提交、失焦拒投、密码不回显、按住方向键切前台不粘键。无输入协议时手动模式仅尝试可映射按键，提示限制 |
| 3 · 尺寸与节奏 | wl_output、缓冲区缩放、wp_viewporter、wp_fractional_scale_v1、帧回调和 wp_presentation | 720p、1080p、4K 间切换，鼠标落点与画面一致。记录帧呈现和丢帧，无法获取真实呈现时间时不伪造回执 |
| 4 · GPU 缓冲区 | zwp_linux_dmabuf_v1 格式与修饰符反馈、导入和释放。按驱动能力接入 linux-drm-syncobj-v1 显式同步，保留 wl_shm 兼容路径 | 真机分别验证导入成功、格式不匹配、设备切换和释放时序。识别软件回退，区分 GPU 合成、直接扫描输出和 DRM 租用 |
| 5 · 游戏与旧应用 | zwp_relative_pointer_v1、zwp_pointer_constraints_v1、空闲抑制。独立评估按需启动 XWayland 和窗口管理，手柄另走输入设备授权 | 游戏能锁定和释放指针。Home、断开与崩溃后解除抓取。Steam 启动器与游戏窗口可来回切换，退出后无残留输入权限 |
| 6 · 真实输出 | 结合 [显示与外设规范](output-and-devices.md) 验证 color-management-v1、显示能力协商、KMS 模式与色彩属性回读。按需评估 DRM lease | SDR、HDR10、HLG 逐项核对源、合成器和电视输出。切回桌面恢复原模式。热拔插和租用撤销可恢复，不重复色调映射 |

每个阶段只公布已实现的协议版本。新增协议前先记录客户端绑定和失败位置。使用 wayland-info 对比内部会话提供的全局对象；外层 Weston 的能力不能算入 Smithay。调试日志只用测试输入，避免保存账号、输入内容或会话令牌。

## 三个验证应用

### VLC

先分别验证 Qt 主窗口和独立视频输出，再合并测试嵌入播放、菜单、文件对话框、暂停和退出。连续截取不同时间的测试画面，确认窗口不是静止首帧。最后接入普通账号 FPK，实测从桌面启动、Home 返回和第二次启动。VLC 作为独立兼容性样例，桌面共享播放仍由 Kodi 提供。

### Steam

按 [Valve 的 Linux 客户端要求](https://github.com/ValveSoftware/steam-for-linux#hardware-and-software-requirements) 先检查 x86-64 运行环境、32 位和 64 位 glibc 与图形驱动。分开记录客户端、网页子进程、游戏的显示后端。仅在客户端实际需要时引入 XWayland。验收依次覆盖登录页、大屏幕模式、启动免费测试程序、返回客户端和退出。账号登录由用户完成。

### Waydroid

按 [Waydroid 环境检查说明](https://docs.waydro.id/debugging/getting-essential-information) 确认宿主内核的 Binder、ashmem 或 memfd 支持，以及 Android 容器服务和图形设备授权。先接入宿主已准备好的运行环境，桌面应用只启动普通用户会话。缺少宿主服务时明确提示，不由 FPK 自动提权或修改内核。先测单个全屏 Android 窗口，再测返回键、触摸映射、音频和多窗口归组。区分隐藏窗口、退出会话和停止宿主服务。

## 验收记录

每条记录写明应用版本、架构、显示后端、运行账号、启动方式、实际显示与输入结果、失败步骤和证据。使用“环境未满足、窗口可见、交互通过、真机通过”分级。嵌套环境不能证明 HDMI、硬解、HDR 或直出效果。

| 样例 | 环境与结果 | 下一步 |
| --- | --- | --- |
| VLC 3.0.20 | Qt 主窗口和动态视频可见，默认视频路径及退出未通过。仅验证命名套接字，未经过 FPK 启动器 | 优先补多连接归组、弹窗和退出回归 |
| Steam | OrbStack 的 Ubuntu 24.04 amd64 隔离容器启用 i386 后已安装双架构依赖，更新器出图并完成更新。主程序在登录前报告用户命名空间不可用 | 在支持普通用户创建 user namespace 的隔离 Linux 环境验证登录页，再测 XWayland 与 Smithay |
| Waydroid | 同一测试环境未暴露 /dev/binder*，未检测到 binder 文件系统。未启动 Android | 在目标 NAS 单独检查内核与服务，不能由容器结果推断 NAS 能力 |

### Steam 双架构验证

Apple Silicon 上用 OrbStack 运行 linux/amd64 容器，普通账号执行了 ELF32 BusyBox 和 i386 glibc 加载器。启用 i386 后可安装 steam-libs-i386、steam-installer 和 amd64、i386 两套 Mesa。启动参数为 `steam -gamepadui`。此次显示环境为 Xvfb 和 llvmpipe，无 /dev/dri，未经过 Smithay。客户端完成更新后，普通账号执行 `unshare --user --map-root-user true` 返回 Operation not permitted。仅能确认当前容器拒绝该操作，尚未定位限制来源。未修改宿主安全配置，未验证登录、游戏和硬件加速。

### VLC 对照试验

OrbStack 独立 Ubuntu 24.04 amd64 容器，普通账号 ubuntu，VLC 3.0.20、Qt 5、软件渲染。外层 Weston headless kiosk 输出 1280 × 720，内层为 fn-compositor。试验使用同一账号的隔离环境，未验证跨 UID 授权。合成器副本 SHA-256 为 `5142f1613465ea6e179708484a168e3482d6b348cab01fdcb880620c592bfb4d`。

1. 单个预连接 WAYLAND_SOCKET 下，Smithay 记录连接，Qt 报无法创建 wl_display。独立视频模式也没有首帧。
2. 在隔离环境中改用命名套接字，Smithay 记录多次连接，Qt 主窗口可见。默认视频输出在本次测试中崩溃。
3. 强制 wl_shm，关闭 Qt 窗口随片源自动缩放后，第一帧采样与两秒后采样显示测试画面和进度均有变化。关闭音频，未测音画同步。播放到设定终点后出现 `double free`，退出码 134。原因待查，下一步应在同一镜像下直连 Weston 做对照。

以下命令仅用于一次性隔离环境。正式包不得通过放宽显示目录权限复用此路径。

```sh
ffmpeg -f lavfi -i testsrc2=size=640x360:rate=24 -t 30 -vcodec mpeg4 test.mp4
env -u WAYLAND_SOCKET QT_QPA_PLATFORM=wayland LIBGL_ALWAYS_SOFTWARE=1 \
  WAYLAND_DISPLAY="$FN_DISPLAY_DIR/fullscreen-native" \
  vlc --ignore-config --no-qt-privacy-ask --no-one-instance -I qt \
  --no-qt-video-autoresize --no-audio --no-video-title-show --vout=wl_shm \
  --stop-time=10 --play-and-exit test.mp4
```

协议参考见 [Wayland 核心协议](https://wayland.freedesktop.org/docs/html/apa.html)、[wayland-protocols 协议库](https://gitlab.freedesktop.org/wayland/wayland-protocols) 和 [text-input-v3](https://wayland.app/protocols/text-input-unstable-v3)。
