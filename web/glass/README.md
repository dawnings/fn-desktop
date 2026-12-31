# 管理端玻璃控件

上游 https://github.com/bilalgursen/liquid-glass ，提交 64e81488d06060c6e5d3a4625a25d8fcf31afc0b。upstream 下为 MIT 授权的原版 GlassLayer 及依赖。使用原生按钮作为宿主，保留焦点、禁用状态和已有事件。折射只在所在的遥控器、页头或对话框局部取样，排除表单及图标。降低透明度或无法建立 WebGL2 时保留 CSS 外观。

在这里运行 npm ci --ignore-scripts 和 npm run build。build.mjs 把原库的样式移到独立 CSS，以适配网关的 CSP。生成的 ../glass.js 与 ../glass.css 随 Rust 静态响应编译，不需要 NAS 安装 Node 或访问外网。更新上游时先复核许可证和样式提取，再运行 tests/ui.cjs。
