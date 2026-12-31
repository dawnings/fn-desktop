# 肥牛桌面应用接入规范 v1 草案

这是新设计，不声明兼容旧 broker 私有线协议。下文“必须”描述互操作要求。预设超时可经真机测量调整。

## 身份与发现

每个包提供静态入口描述或包内最小启动端。桌面从受信任的安装记录绑定包名、UID、可用版本和固定端点。注册表按包和入口唯一，卸载即撤销。launch 只传入口 ID 与结构化参数。应用不得提交任意命令、库路径、Kodi 方法或窗口 XML。桌面只展示已验证的入口。

```json
{"version":1,"appId":"fn-desktop-film","name":"肥牛影视","entries":[{"entryId":"home","name":"影视","required":["surface","input.nav","media.play"],"optional":["input.text"]}]}
```

沿用 Linux Unix 域通信模型，建议 SOCK_SEQPACKET，双向 SO_PEERCRED 对照固定账号并拒绝 root、未知 UID 和身份冒用。抽象地址只负责定位。握手 hello → welcome 协商主版本与能力交集，缺必要能力拒绝，缺可选能力在 UI 禁用。平台分配随机 sessionId，绑定对端连接、UID、应用和本次激活。断线立即撤销。单包可有多个入口，同时最多一个前台会话。

每包一个 UTF-8 JSON 对象，控制报文上限 64 KiB，截断或未知操作拒绝。请求 id 在连接内唯一，重复请求返回已缓存结果，同 id 不同内容拒绝。事件 seq 单调增长，出现缺口用 state.snapshot 重同步。FD 仅通过已授权通道 SCM_RIGHTS 交付并检查类型、数量和会话。无关 FD 立即关闭。

```json
{"v":1,"id":"q1","op":"media.seek","sessionId":"S7","body":{"generation":9,"entryId":"ep2","activeIndex":1,"positionMs":90000}}
{"v":1,"id":"q1","ok":true,"body":{"accepted":true}}
{"v":1,"seq":45,"event":"media.state","sessionId":"S7","body":{"generation":9,"entryId":"ep2","activeIndex":1,"state":"paused","positionMs":90000,"durationMs":180000,"canSeek":true,"canPause":true}}
{"v":1,"id":"q2","ok":false,"error":"STALE_TARGET"}
```

## 单前台生命周期

| 阶段 | 动作及约束 |
|---|---|
| HOME | 仅系统桌面可见。选入口后桌面发 app.activate，附 sessionId、entryId、grants、deadlineMs |
| STARTING | 应用申请 surface 或提交 media.open。app.ready 表明应用初始化完成。合成器确认授权 surface 首帧后才覆盖桌面并转交输入。建议 10 秒无首帧终止 |
| RUNNING | 同一前台会话内，应用界面、Kodi、游戏三种输出只能有一个主画面。媒体播放期间原应用仍是会话所有者，冻结其被遮盖的渲染。BACK 可停止播放并返回原焦点 |
| SWITCH_PENDING | 第二应用或管理页请求切换时显示系统确认，冻结普通输入，5 秒默认取消。switchId 必须匹配，取消恢复旧焦点，确认进入 EXITING |
| EXITING | HOME、卸载、断连、切换、显示丢失触发。先拒绝新控制、收回输入，再发 app.exitRequested，携带 reason、deadlineMs 和最后进度。应用释放资源，回 app.exited。桌面停止 Kodi、撤销窗口和音频并验证已退出，再回 HOME 或激活下一应用 |

建议宽限 3 秒。桌面只能终止自己有权管理的进程。其他 UID 必须由对应包内启动端持 pidfd 同 UID 回收，TERM 后 1 秒仍存活再 KILL。退出回执不能替代实际窗口消失和进程退出检查。无回执时撤销显示和输入，回 HOME 并隔离故障入口，保留诊断。启动端须监视桌面连接，断开时自行回收。无挂起、托盘、后台播放和自动复活。启动端不运行应用业务。

## 能力与输入

| 能力 | 授予范围 |
|---|---|
| surface、audio.output | 仅本会话一个受控 Wayland 客户端连接及音频流。游戏自行绘制，无需 Kodi。禁止传 DRM master 或整个公共显示目录 |
| input.nav、input.gamepad | 遥控、键盘、手柄只发给焦点对象。优先级为 HOME、系统模态、当前画面。禁止 Wayland 与控制通道重复投递同一按键。焦点切换发合成抬键并清空长按 |
| input.text | 应用发 text.focus 携带 focusId、类型和长度限制。经授权的遥控键盘发 text.commit，支持任意 UTF-8 文本，编辑键另发。校验会话和焦点，失焦丢弃。密码不回显、不记录、不广播 |
| bluetooth、wifi | 应用可读获准的设备摘要、请求系统配对或连接面板。改变主机状态须管理员确认并由有授权的系统服务执行。拒绝直接传总线、原始设备或密钥。缺少支持返回 UNAVAILABLE |
| media.play | 仅控制自己申请的播放器实例。控制端需另验用户身份、会话归属和目标代次 |

## Kodi 适配

1. media.open 提交已授权的本机绝对路径或批准的直播源引用、entryId、activeIndex 和起播位置。路径由后端核对用户 ACL、包可读性、授权根及文件类型，客户端传入的 UID 无效。拒绝目录穿越、符号链接逃逸、Kodi 特殊 URL 和拼接选项。对可变目录优先使用打开后验证的文件描述符配合 Kodi 本地读取适配，按路径重开仍有竞态，限可信目录。媒体数据不经过控制器。
2. 桌面串行化每次换源，分配新 generation，撤销旧目标，再经私有通道 Player.Open。用 Player.GetActivePlayers、GetItem 核实新条目，GetProperties 取 speed、time、totaltime、canseek、canpause。播放器 ID 由桌面确定。旧打开请求未落定前不要并发提交下一次，可合并到最新台。代次与实际打开结果无法对应时保持 preparing，超时清理。
3. media.play、pause 映射 Player.PlayPause 的显式布尔 play。media.seek 以毫秒绝对时间映射 Player.Seek 的 value.time。media.stop 映射 Player.Stop。next、previous 回给应用决定新条目，直播由应用负责换台。无时移时隐藏拖动，时长未知传 null。每秒及状态变化推送 media.state，暂停、停止、结束、错误、退出立即推送。应用保存断点。
4. 旧 UI 以秒发送相对 seek，pause 按钮实际发 toggle。旧请求体缺少代次、条目和索引，必须在用户动作捕获时补齐。禁止用写入时最新状态补填旧目标。桌面在同一串行队列内核对 appId、sessionId、generation、entryId、activeIndex，发送前再次核验。回读成功再更新确认状态。旧页面仅在五项一致时合并状态。重复 toggle 以请求 id 去重。
5. bridge.rs 只实现已鉴权后的控制映射。打开、状态采集、私有传输、队列及回执需在现有 src/player.rs 接入。必须覆盖 NOT_RUNNING、STALE_TARGET、UNSUPPORTED、BAD_POSITION、DENIED、UNAVAILABLE、TIMEOUT，故障不可改变其他会话。

## 应用注册与显示策略

所有应用都可以在注册时选择显示模式。桌面从可信注册表读取模式，应用提交的窗口标题、app_id 和全屏请求不能更改策略。默认 fullscreen。未识别的模式拒绝注册。输入方式单独声明。

- fullscreen 允许桌面在应用或其播放器画面上绘制系统提示和音量条。
- exclusive 和 lease 全程禁用桌面浮层，包括音量、通知和模态框。进入时清空旧提示，退出时不补弹。需要确认的系统操作应先返回桌面。音量操作、Home 和应用自行绘制的菜单、字幕不受影响。
- lease 表达申请硬件租用的意图。显示后端可用性需独立报告。嵌套后端只实现独占焦点与免打扰，不向应用授予 DRM 设备。恢复合成时仍保留原策略。

当前启动握手的 version 2 只标识传递 Wayland FD 的 provider 私有消息。它与本文目标协议的版本独立。[实现说明](../../shell/README.md) 列出了现有限制和测试方法。
