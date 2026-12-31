# 0.1.6 取证、显示与权限

解包根目录 `vendor/display-control-community-0.1.6`（本地参考资料）。以下路径均相对该目录。依据本地 FPK 静态检查，未在 NAS 执行。外包 41 条、app.tgz 4728 条，末尾重复的 config 目录和四份配置与已解文件一致。哈希用于固定用户提供的版本，未验证发布签名。

## 应用接入

| 原文件 | 可确认的行为 |
|---|---|
| manifest、app/ui/config、app/ui/adapters/fileHost.js | x86 0.1.6，最低版本 1.2.0401。主入口、外观和播放器共用网关 socket。视频、音频、图片和 PDF 有隐藏的文件关联入口，path 进入文件宿主页。入口 allUsers 不代表用户已获操作权 |
| cmd/main 约 415–441 行 | 平台 broker 接收 socket、管理 UID、身份状态、兼容表、Wayland 环境、DRM 状态和 Shell socket 参数。用 platformctl list 探活 |
| app/config/adapter-compatibility.json、app/adapter-candidates/*/{candidate,device-validation,source-input}.json | 兼容表 desktopId 为 fn-desktop，Rust 适配器范围 [0.1.0,1.0.0)，能力协议 [1.0.0,2.0.0)。候选 0.1.3 标注平台协议 0.3 与能力协议 1.0，设备身份验证待定。src/transport.rs 等只有指纹 |
| app/qml/Shell.qml 210–262、278–326、415–433、821–842 | registeredApps 排序，单入口 openThirdParty(appId,entryId)，多入口展开。switchPrompt 通过 switchId 确认或取消。应用持有输入时保留 HOME。桌面被盖住时释放部分 Loader |
| app/ui/adapters/player.js 9–17、app/ui/admin-commands.js 285–326、app/ui/page-home.js 1367–1369 | 读取 status/base、platform/apps 和播放器状态。按运行态和代次合并，发送前检查当前条目。切换提交 switchId 与 confirmed。旧控制写入携带 appId、sessionId、action、可选 seconds，代次检查仍在客户端 |
| cmd/community-supervisor 28–86、207 附近 | 同 UID 守护、pidfd、先 TERM 后 KILL、对端 PID/UID 检查、拒绝 UID 0 |

app/bin 下可见 platform-broker、platformctl、platform-game-output、platform-media-player 等。二进制字符串中可见 FN_PLATFORM_APP_ID、FN_PLATFORM_SESSION_ID、FN_GAME_CONTROL_SOCKET、OUTPUT_PROCESS_OWNER_MISMATCH、output-exit-receipt 等，指向会话身份和输出进程准入。仅据字符串无法确定报文格式、调用顺序和鉴权覆盖率。控制器、broker、页面均含直播逻辑，迁移时频道和节目单统一归直播应用。

## 显示会话

原文件 app/bin/display-center-session 可直接阅读。私有 Weston 版本见 app/weston-runtime/version。

| 行范围 | 启动与故障行为 |
|---|---|
| 1–47、82–110 | setsid 归组，拒绝 root，非 VT，校验带显卡标识的输出、模式和方向。私有 Weston 16 与 weston-session-gate.so 成套加载 |
| 140–206 | Qt 走 Wayland。生成 weston.ini，选定连接器，其他输出禁用。DRM 后端、自动渲染、允许没有输入设备。SDR 用 xrgb8888，HDR10 用 st2084，HLG 用 hlg，两种 HDR 均配置 bt2020rgb 与 xrgb2101010 |
| 224–232、268–311 | 内建 libseat 和私有 seatd，非 VT。仅在 SDR 遇到指定 LCMS 能力错误时重试一次。显式 HDR 失败不能静默降级。拒绝 llvmpipe、softpipe、swrast 等软件路径 |
| 384–400、451–479 | 检查覆盖进程身份及回执、等待 Shell READY 和进程验证，然后写 display-output-state.json，runtime 目录 render 组 0710、socket 0660，最后发布 session-ready |

旧状态文件根据配置写入，不能证明 HDMI 端实际收到 HDR。新实现由合成器独占 KMS，应用或 Kodi 提交 Wayland 画面，桌面只裁决焦点和模式。授权客户端须由合成器支持的准入机制创建专属连接，按会话撤销。简单关闭桌面持有的 FD 副本无法断开已转交的客户端。需要合成器主动断开及验证，禁止把所有 render 组成员视作已注册应用。

## 权限对照

旧 config/privilege 写明 run-as=root，加入 video、render、audio、input、OfficialAppUsers。cmd/main、cmd/install_init、cmd/install_callback、cmd/upgrade_callback 在特权入口校验受信路径，再 runuser 到固定包账号。config/resource 声明 logs、state 共享以及 trim.file.userAccess、trim.file.userAcl。旧策略仍有 root 启动阶段。此处不能推断所有 NAS 默认支持无特权独占显示。

新包全部 run-as=package，拒绝 UID 0。仅输出服务所在包按实机节点申请必需组。游戏如确实需要 GPU，单独核准 render。普通应用不加入 input、video 等高权限组。输入和音频由系统或桌面代理。网关登录、管理员操作、应用身份、文件 ACL 分开检查。只申请实际调用的 scope。拒绝世界可写 socket、修改宿主权限、替其他包打开任意文件。无可用 seat、DRM master、音频、蓝牙或 Wi-Fi 授权时，分别报告原因并禁用相关功能。管理页保留可用。

## 真机验收清单

1. 三个不同包账号启动。尝试未知 UID、重放旧控制、撤销目录授权、错误连接器和重复启动，均应拒绝。杀掉前台或模拟无响应，确认清屏、音频释放、手柄和键盘无残留事件。
2. 先验证 1080p SDR，再测 4K 23.976、50、59.94 Hz、HDR10 和 HLG。分别记录源色彩、Kodi 硬解与输出、合成器协商、KMS connector 的 HDR_OUTPUT_METADATA、Colorspace、位深配置及电视信号信息。分开显示请求值、已应用值、实际观测值，缺证据显示未知。模式切换超时恢复上个已验证 SDR 模式并提示。
3. 对同一片源比较 Kodi 单独运行、桌面覆盖后播放、打开 OSD 三组。预热后连续播放十分钟，记录解码器、丢帧、重复帧、帧间隔 P95/P99、音画漂移、CPU/GPU 和内存。核查 DMA-BUF 导入及直接扫描输出实际状态，禁止预设零拷贝。测试快速换台、拔插 HDMI、断音频和 HDR 退回桌面。
4. 虚拟机软件渲染仅验证流程。当前未取得 NAS 端 HDR、硬解或流畅度数据。
