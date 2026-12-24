# Synra 基础插件

[插件仓库](https://github.com/synra-rs/synra-plugin-synra) · `@synra-plugin/synra` · `synra.synra`

在可信局域网中配对 Windows 和 Android。两端都要使用支持选中文件、自动粘贴的新宿主。电脑导入 `synra.synra`，点「安装并启用」，同步到手机并接收。Android 首页会出现「传文字和文件」。旧的剪切板插件使用不同的 ID，可自行停用。

| 手机操作 | 电脑端准备 | 结果 |
| --- | --- | --- |
| 复制电脑选中 | 在网页、Codex 或支持选区的编辑器中选中文字，保持前台 | 在手机输入框粘贴可看到选中的文字 |
| 发送复制内容 | 将光标放入目标输入框 | 电脑剪贴板更新并发送一次 Ctrl+V，不按回车 |
| 获取电脑选中文件 | 在资源管理器里选中一个本地普通文件 | 在手机的「文件收件箱」接收并按需另存 |
| 选择并发送文件 | 保持电脑在线 | 手机选文件并核对目标，电脑从收件箱接收 |
| 系统分享 | 保持电脑在线 | 从 Android 文件管理器分享给 Synra，选择在线电脑，点「发送分享的文件」并确认 |

## 从 0.1.1 升级

0.1.2 通过清单的 `home.actions` 声明手机首页「传文字和文件」，通过 `plugin.actions` 声明「文件收件箱」。系统分享独立使用 `shareHandlers`。电脑端沿用原有操作。

先更新两端宿主和打包 CLI 到支持 `contributes` 的版本。已有安装请停用后分别导入新版并核对权限。隐藏首页入口不会停用插件，仍可从插件库打开。

## 从 0.1.0 升级

新版宿主通过 `transfer-selection` 请求前台文件。旧包使用的 `transfer-send("foreground")` 会被新版宿主拒绝，即使选中了文件也可能提示需要选择文件。

先更新支持 Codex 选区的 Windows 客户端。如果两端都装了旧插件，请分别停用旧版、导入 0.1.1 并核对权限。无需卸载或重新配对。「同步到其他设备」只适用于尚未安装该插件的设备。

## 权限与边界

- 第一次启用默认授予本机可用的权限。停用插件后可调整授权。多个配对电脑时先选目标，操作不会自动改发到另一台电脑。
- 纯文字每次最多 1,024 个 UTF-8 字节。保留换行和制表符。手机只在前台响应按钮操作，不监听后台剪贴板。离开页面后，迟到的选区回复不能再写入手机剪贴板。
- Windows 用 UI Automation 读取选区，拒绝可识别的密码框。Chrome、Edge 等浏览器和 Codex 桌面窗口无法直接提供选区时，有快捷键权限才尝试 Ctrl+C。只读取本次复制后由目标进程新写入的文字。未授权直接分享时恢复本机预览，仅适用支持选区读取的编辑器。
- 关闭 `platform:paste-clipboard` 后仍能写入电脑剪贴板，需要手动粘贴。快捷键送达后，目标应用仍可能拒绝粘贴。请在目标输入框中操作，尤其避免终端等会直接执行多行文字的窗口。
- 电脑选中文件需要 `file:transfer:selection` 和 `file:transfer:send`。只有发起本次请求的已配对设备能接收。读取资源管理器选择时会触发 Ctrl+C。网页复制兜底和文件选择都会替换电脑剪贴板。文件夹、多选和 UNC 路径不支持。
- Android 选文件单个上限 256 MiB。系统分享接受带临时读取权限的 `content://` 文件，一批最多 8 个，逐个确认。`application/x-synra` 仍进入插件导入流程。卓易通内的 Android 分享面板与鸿蒙系统分享面板需分别验证。
- 宿主管理文件内容与临时句柄，插件只能使用单次选择凭据及传输状态。电脑回复已排队时，仍要在手机上接收。当前局域网传输未加密，请勿传送敏感信息。

## 本地构建

使用仓库固定的 Rust 工具链，按 Cargo.toml 中 SDK 的提交版本构建 `synra-plugin` CLI。

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --target wasm32-unknown-unknown -- -D warnings
cargo test --locked
synra-plugin build
synra-plugin verify --dir dist
synra-plugin pack --dir dist --out dist/synra.synra
```

在原生 App 仓库中运行双端回环测试。系统选区和剪切板使用内存样例，设备通信、权限、插件加载和界面交互走正式实现。

```powershell
$env:SYNRA_PLUGIN_PACKAGE = (Resolve-Path ../synra-plugin-synra/dist/synra.synra).Path
cargo test --locked -p synra-mobile --lib tests::synra_plugin -- --ignored
```
