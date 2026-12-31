# 输出、外设与 Liquid Glass 实施约定

## 现状和代码入口

桌面与影视分别为同级 Git 仓库，默认目录名飞牛桌面、飞牛影视。桌面 scripts/controller.sh 编译 controller 与 live，scripts/provider.sh 打直播包。影视独立运行 scripts/build.sh 和 scripts/package.sh，传 x86_64/generic 或 arm64/rk3576。联调脚本 scripts/test-package.sh 从同级影视目录读取分架构 film-stage.txt，可用 FN_FILM_REPO 指向其他检出路径。0.4 的影视专属界面还留在桌面端，下一步迁往影视进程。

- 已有实现见 [Rust 策略](../../src/output_policy.rs)。match_source 和 route_state 为纯决策，暂未挂到 Kodi、KMS 或音频服务。策略测试不能代替硬件验收。
- [管理端 CSS](../../web/style.css) 已在现有入口试用 Liquid Glass。延续旧包信息结构、导航、焦点和卡面比例。电视端 Slint 或 GPUI 待实测选型，视效与渲染框架解耦。不要引入 Qt。
- [旧包证据](evidence.md) 记录原始脚本依据。[协议](protocol-v1.md) 描述下一版。旧二进制私有帧格式仍未证实。

## 匹配源动态范围与帧率

默认开启两项匹配。Kodi 向桌面提交源传递函数、色域、矩阵、量化范围、位深、HDR 元数据与有理帧率。源标签缺失先等解码帧，不能凭 10 bit、HEVC 或片名判 HDR。能力按输出连接代次、模式、刷新率、GPU、驱动、合成器、接收设备共同取交集。电视 EDID 只是一项证据。显示器支持 HDR 和当前实际正在输出 HDR 分开显示。

| 源 | 已验证输出能力 | 决策 |
|---|---|---|
| SDR | SDR 或 HDR | SDR。清除上个节目的 HDR 元数据，恢复 SDR 色彩与 UI 白点 |
| HDR10 | PQ 可用 | PQ，保留有效静态元数据，避免重复映射 |
| HDR10 | 仅 SDR | 由一处执行 PQ 到 SDR 的色调与色域映射 |
| HLG | HLG 可用 | HLG，直播切台后重新检测 |
| HLG | 仅 PQ 或 SDR | 有经过验证的 HLG 转换器才转换，否则报告不可用 |
| HDR10+ | 缺动态链路 | 兼容 HDR10 基础层，再按 PQ 处理 |
| Dolby Vision | 当前 Profile 无完整链路 | 仅使用已确认兼容的基础层。无兼容层时明确提示，不能把 Profile 5 当成普通 PQ |

动态元数据格式并非画质等级。亮度由内容、目标显示和映射器共同决定。透传时交给支持的电视处理，转换时按可靠的目标峰值和源信息压缩高光。源元数据未知时不编造数值。优先本机路径硬解、GPU 色彩变换或直接扫描输出，显示转换无需重新编码。转码只有在另有解码或分发需求时单独协商，不默认启动。

当前 scripts/compile.sh 选择 Kodi 21.3 Wayland + GLES。vendor/kodi/xbmc/windowing/WinSystem.h 的默认 SetHDR 返回 false，wayland 目录没有相应覆盖。gbm/WinSystemGbm.cpp 的 SetHDR 直接走 DRM Atomic，不能同时让它和 Weston 持有 KMS。LinuxRendererGLES.cpp 1735 附近的映射分支检测 PQ 和 BT.2020，不能由此推断 HLG 已可映射。

实施时先补 Kodi 到合成器的色彩描述与确认通道。仅在合成器明确承接源色彩、渲染路径正确时关闭 Kodi 的 SDR 映射。不能只把 SDR 像素贴上 PQ 标签。字幕、菜单及玻璃浮层按 SDR 参考白适配，验证带 OSD 与不带 OSD 两种状态。

按首帧前探测 → 生成候选 → 测试提交 → 实际提交 → 回读 → 放行画面执行。优先精确或整数倍帧率，区分 24000/1001 和 24。相同模式不重复切换，快速换台合并请求。操作携带 sessionId、generation、输出连接代次。热插拔、旧回执或超时撤销旧计划，失败恢复上个可用模式并重新选映射。退出恢复桌面模式。区分请求、合成器已接纳、KMS 已提交和电视已验证。无实测不得宣称 HDR 已输出。

## 蓝牙与音频

旧包根目录为 vendor/display-control-community-0.1.6。

| 旧实现 | 新版处理 |
|---|---|
| cmd/main 89–92、187–193、262–278、1135–1166 | 默认 pipewire-bluez。专用 PipeWire、Pulse 兼容 socket、ALSA 配置，独立 display-audio-outputs 和 display-peripheral-agent。保留逻辑分工，实际进程数按隔离需求决定 |
| cmd/main 968–1065、1090–1097 | 遗留 BlueALSA 恢复函数描述了已连接却无音频传输的问题。社区版启动函数直接返回，旧回调不会再启动第二个 A2DP 所有者。新版检测已有服务，不抢占宿主蓝牙，不重连全部已配对设备 |
| app/ui/adapters/pairing.js 12–25、peripheralState.js | 已配对、已连接与待确认分开，支持比对、显示 PIN、输入 PIN、通行码和授权。确认绑定设备、请求 ID 和期限，拒绝过期应答。发现结束收回扫描，不影响手柄和键盘 |
| app/ui/adapters/audioOperation.js 14–29 | 区分已保存、待恢复、检查中、已应用、失败与结果未知。延续旧版的意图和实际路由双重证据 |

音频链路为前台 PCM → 会话虚拟输出 → 路由 → HDMI、USB 或蓝牙。物理设备和输入、输出端点分开建模。外设页负责发现、配对、连接与忘记，声音页负责输出、编码和音量。应用音频格式、实际设备格式、系统音量、设备音量分别回读。蓝牙连接不等于 A2DP 就绪。HDMI 压缩音频直通需接收端和路由支持，蓝牙、混音或重采样场景使用已解码 PCM，切换后重新校准延迟。

切换时记录会话、媒体代次、operationId 和目标 endpoint。待播放器与音频图同时确认后显示已应用。闲置只保存偏好。耳机掉线优先暂停并提示，避免意外外放。声音恢复只处理获准的目标音频端点，不对 HID 执行断连重连。管理员变更设备，应用仅申请当前会话能力。

## IPC 演进与验收

现有 src/ipc.rs 使用抽象 UnixStream、双向 UID 检查、4 字节大端长度和 JSON。新 v1 控制协议若选择 SOCK_SEQPACKET 须用新地址和显式协商，保留原 provider 通道传片单。不得把旧服务当成新控制端。媒体状态、音频操作和配对分别建立幂等键，事件断档必须重读。

Liquid Glass 用于导航、遥控器、选中焦点和短时提示。电视播放期间不读回视频做全屏折射，优先缓存壁纸或使用局部材质。弱 GPU、降低透明度和高对比度模式提供实色回退。验收须覆盖电脑与手机、遥控长按、列表 1000 项、亮暗壁纸、HDR 字幕、播放时打开和关闭浮层、HDMI 热插拔、蓝牙音频与手柄并用、切台时旧操作晚到。
