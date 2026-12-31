# 肥牛桌面架构决策稿 · 从 0.1.6 迁移

管理页的材质、布局、状态和验收以[管理端设计规范](admin-design.md)为准。

第三方应用接入顺序、协议缺口和分级验收见 [Wayland 兼容性路线图](wayland-compatibility.md)，覆盖 VLC、Steam 和 Waydroid。

桌面提供标准能力、应用自带业务和画面、单前台、Kodi 播放、去掉 QML。本稿定义目标。[0.6 x86 实现与注册方法](../../shell/README.md)已在 OrbStack 测试。真机输出仍需单独验收。

[协议草案](protocol-v1.md) · [取证记录](evidence.md)

## 开发入口

- [管理端](../../web/index.html)提供遥控器、键盘、设备设置和应用入口。
- [电视启动器](../../shell/src/home.slint)和[合成器](../../compositor/src/main.rs)负责焦点、桌面画面与应用切换。
- [播放控制](../../src/player.rs)通过私有连接调用 Kodi。旧包恢复素材不随本仓库分发。

## 拆分原则

| 所有者 | 长期职责 | 不能承担 |
|---|---|---|
| fn-desktop 中的 Rust Core | 包身份、入口注册、单前台状态机、能力租约、输入分发、授权、管理网关 | 媒体库、剧集、频道、歌单、游戏规则 |
| 同包 Shell 与输出服务 | 启动器、切换确认、系统提示、显示器与音频路由、合成器、外设适配 | 应用业务布局、远程加载应用可执行代码 |
| 同包 Kodi worker | 按会话打开已授权源，解码、同步、音轨、字幕、播放 OSD、回报真实状态 | 桌面主页、应用注册、网络凭据、媒体目录索引 |
| 独立应用 FPK | 业务、登录、元数据、断点、频道、自己的画面和启动入口 | 修改全局输出、抢 HOME、直接操作其他应用和 Kodi |
| 每个应用的包内启动端 | 校验桌面身份，按需创建及回收本 UID 的前台进程，向桌面回执 | 在后台维持播放、联网刷新、持有设备 |

桌面本体可保留文件管理器授权打开与播放这一标准入口。影视、直播分别注册。音乐未来走相同协议。应用不需要 Kodi SDK，也无需和桌面使用同一 UI 框架。

### 电视渲染决策

x86 使用 Rust + Smithay 管理单前台，启动器、影视和直播均为独立 Slint Wayland 客户端。Weston 只提供 OrbStack 的外层虚拟输出。Kodi 作为独立播放器客户端，继承发起播放的前台显示策略。业务连接只传控制、元数据和素材，禁止传输整帧界面。当前 wl_shm 仍涉及缓冲区读写，实际 GPU 后端、热插拔、4K 和 HDMI 输出待真机验证。

经典主题沿用 Shell.qml 的深蓝渐变，影院主题参照 CinemaHome.qml。1920×1080 基准，卡面 16:9，普通横屏按五个槽计算，卡宽为扣除两侧内边距和四个间隙后除五再乘 0.89。少卡左对齐。用 usageCount、lastUsed 降序再按名称与 ID 排序，焦点按 appId 恢复。更多应用按可视列数导航，多入口先选入口。窗口变小时保持选中项可见，列表虚拟化，壁纸按屏幕尺寸限采样至 1280×720，文案按局部背景对比度着色。覆盖后停止桌面动画、卸载大图。原来的应用覆盖态忽略普通导航，系统确认框需先取得独占焦点。

### 管理端接线

将 staged/ui 映射到 /app/fn-desktop/，静态资源按相对位置提供。兼容层由 Rust 网关鉴权并适配下表。页面仍含旧版 build-id、全部旧入口和旧请求体，属于迁移材料，不能直接公开部署。发版重建资源版本号、核对文件关联 ID、裁剪未接业务和调试信息。

| 目标相对路由 | 内容 |
|---|---|
| api/v1/status/base、platform/apps（同 api/v1 前缀）、api/v1/events | 从同一有序快照生成 content、state.applications、设备状态和 SSE，断线重拉 |
| api/v1/platform/switch-decision | 检查当前 switchId 和用户权限，一次性确认 |
| api/v1/input/action | 当前焦点输入，文本只进已授权输入框 |
| player/api/status、player/api/control | 对齐 appId、sessionId、media，补齐代次与条目校验后再启用写入 |
| appearance/api/v1/appearance、api/v1/display/outputs、api/v1/audio/outputs | 分离用户外观和管理员硬件更改，变更返回操作 ID，等回读完成 |

### 实施顺序与退出条件

1. 冻结 0.4 的包账号、文件授权、私有 Kodi 通道。并行做新版管理只读快照与原版界面对照。不要直接覆盖当前 web/。
2. 先接通一个外部测试应用，自注册、首帧、输入、HOME、超时退出、重复启动全部通过。旧 apps.d 的 window 仅作迁移适配。新入口不要求更新 Kodi 皮肤。
3. 用影视验证应用画面 → Kodi → 返回原选集焦点，再用直播验证连续换台。移走 0.4 桌面包里的业务模板和常驻业务同步。通过后替换旧启动器。
4. 独立游戏样例只申请画面、音频、手柄。确认无 Kodi 进程依赖、无后台输入、拔 HDMI 或崩溃能回桌面。按证据清单验收 HDR。

### 复现

在项目根目录设置 FPK 为原文件绝对路径，使用 Python 3.12+。原包 SHA-256 固定在 restore.py。

```sh
python3 recovery-016/restore.py "$FPK"
cd recovery-016
python3 stage.py
cargo test --offline
```

解包位于 vendor/display-control-community-0.1.6。original 是经比对的 401 份源文件，含 184 份 .test.mjs。staged 为 200 项素材及一份样式 JSON。已检查哈希、HTML 本地脚本和样式引用及 Rust 映射。未执行旧二进制、旧测试、浏览器联调、真机显示或安装。

最新实施记录见 [输出、外设与 Liquid Glass](output-and-devices.md)。
