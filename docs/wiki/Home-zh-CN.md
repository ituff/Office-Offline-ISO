# Office LTSC 离线安装 ISO 制作工具

[English](Home.md) · [项目仓库](https://github.com/ituff/Office-Offline-ISO) · [下载 1.0](https://github.com/ituff/Office-Offline-ISO/releases/latest) · [0.9 说明](https://github.com/ituff/Office-Offline-ISO/releases/tag/v0.9.0)

> **状态：** `1.0` 正式版（原 `beta` 预发布已更名为 `0.9`）。制作端 → ISO → 断网安装的闭环已在干净 Windows 虚拟机里对 LTSC 2024 / 2021 / 2019 验证；仍有少量发布检查未完成，见[已知限制](#已知限制)。

## 这个软件能做什么

它由**两个程序**组成：

1. **`OfficeIsoBuilder.exe`（联网电脑上运行）**：向导式制作端。通过微软官方 ODT 下载 Office LTSC 安装文件，校验微软签名，嵌入安装端，生成 `manifest.xml`，打成 UDF ISO，并输出 `.sha256` 校验文件。
2. **`OfficeInstaller.exe` / `OfficeInstaller64.exe`（光盘里运行）**：离线安装向导。读取清单，让你选择产品、组件、语言、架构，**一次** `setup.exe /configure` 装完所有产品，并可通过微软官方 `ospp.vbs` 配置激活。

支持的内容：

- Office LTSC **2024 / 2021 / 2019** 批量授权版（一张盘放一个版本）。
- **x64 与 x86**，可以同时放进同一张 ISO。
- 约 **95 种 Office 语言**；第一个选中的语言成为 Office 界面语言，其余作为语言包。
- 每个版本六个套件：Office 专业增强版 / 标准版、Visio 专业版 / 标准版、Project 专业版 / 标准版；可排除 Access、Outlook、Skype for Business 等组件。
- 向导界面支持 **11 种语言**：简中、繁中、英、日、韩、德、法、西、葡、俄、意，跟随系统语言。
- 激活可填写 KMS 服务器和端口，并选择光盘内置 GVLK 或手输 MAK。**不内置任何 KMS 地址，不包含破解或仿真程序。**

## 为什么做

旧项目是一套固定配置的 PowerShell 脚本：

- 只能做一种 ISO：LTSC 2024、仅 64 位、5 个产品、3 种语言。
- 产品和语言清单写死在两处，改一处必须同步改另一处。
- 安装时对每个产品各调用一次 `setup.exe /configure`，慢且容易出错。
- 界面是 .NET Framework WinForms，构建脚本绑定单机目录结构。

重写后变成通用工具：

- **一盘多选**：清单是安装端唯一的数据来源。换清单就换界面内容，不用重新编译安装端。
- **目标机真离线**：安装端没有网络代码；CRT 静态链接，干净的 Windows 直接运行，无需运行时（约 598 KB / 686 KB）。
- **一次安装**：所有产品、语言、排除项写进同一份 ODT 配置。
- **激活边界清晰**：只调用 `ospp.vbs`，参数由用户填写。
- **可维护**：通过微软 `windows` 库调用原生 Win32 控件，不引入界面框架；多语言、高分屏缩放都有统一处理。

## 如何使用

### 第 1 步：制作 ISO（需要联网）

1. 从 [Releases](https://github.com/ituff/Office-Offline-ISO/releases/latest) 下载 `OfficeIsoBuilder.exe`，在 Windows 10/11 x64 上运行。之后可在页脚「检查更新」或关于窗口里检查 GitHub 最新版本，经 `jscdn.msone.top` 加速下载并校验后一键安装重启。
2. **欢迎页**：查看网络 / 磁盘 / 缓存 / ODT 状态，可修改缓存目录。
3. **版本页**：选 LTSC 2024/2021/2019、build（默认最新）、架构（64 位和/或 32 位）。
4. **产品页**：决定安装界面里显示哪些套件、哪些默认勾选。勾选不影响 ISO 体积。
5. **语言页**：搜索或用预设（简中 / 繁中 / English / 日本語 / 中英日）；右侧可排序，**第一项就是 Office 界面语言**。
6. **输出页**：设置卷标、输出目录与文件名。
7. **摘要页**：核对后点「开始制作」。首次下载约 4–8 GB，之后复用缓存。
8. **完成页**：把 ISO 和 `.sha256` 拷到 U 盘/光盘，或在目标电脑上挂载 ISO。

| 制作端：选择产品 | 制作端：选择语言 | 制作完成 |
|:---:|:---:|:---:|
| ![制作端产品](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/builder-products.png) | ![制作端语言](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/builder-languages.png) | ![制作完成](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/builder-done.png) |

### 第 2 步：从光盘安装（全程不需要网络）

1. 打开光盘根目录，运行 **`OfficeInstaller.exe`**。在 64 位 Windows 上会自动转交 `OfficeInstaller64.exe`。
2. **环境检测**：系统位数、已装 Office、正在运行的 Office 程序、系统盘剩余、光盘内容。
3. 依次走 **产品 → 组件 → 语言 → 架构 → 确认**；不合法的选择会被禁用并说明原因（例如已装 Office 时架构被锁定）。
4. 在确认页阅读许可声明并勾选「我已阅读并同意」，「一键安装」才会启用。
5. 安装时显式传入 `SourcePath`，不会回退到联网下载。完成后显示退出码与日志路径。

| 安装端：选择产品 | 确认与激活设置 | 安装完成 |
|:---:|:---:|:---:|
| ![安装端产品](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/installer-products.png) | ![确认页](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/installer-confirm.png) | ![安装完成](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/installer-result.png) |

### 第 3 步：激活（可选）

在结果页可以：

- 填写所在组织的 **KMS 服务器**与端口（默认 `1688`）；
- 使用光盘内置 **GVLK**，或取消勾选后手输 **MAK**；
- 点「激活」，之后可「查看许可证状态」或「清除 KMS 设置」。

程序只调用 `cscript ospp.vbs` 的 `/inpkey`、`/sethst`、`/setprt`、`/act`、`/dstatusall`、`/remhst`。截图里用的是占位地址 `kms.example.com`，产品中不写入任何真实服务器地址。

## 从源码构建

```powershell
rustup target add i686-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File src\build.ps1
```

需要 Rust 稳定版（CI 固定 1.96.0）、VS Build Tools 和 Windows SDK（`rc.exe`）。产物在 `dist\`。推送 `v*` 标签（如 `v1.0.0`）会触发 GitHub Actions：构建、测试、打包并发布版本。

## 已知限制

- 程序**未做代码签名**，首次运行可能出现「未知发布者」提示。
- 双击盘符能否自动启动取决于 Windows 的自动播放策略；根目录可见的 `OfficeInstaller.exe` 是可靠保底入口。
- 双击盘符与未签名提示的人工观察、下载取消与磁盘不足错误路径测试仍待补。
- 一张 ISO 只放一个 LTSC 版本；批量授权与微软二进制的再分发条件由使用者自行确认。

## 许可证

GPL v3（SPDX: `GPL-3.0`）。生成的 ISO 内的 ODT 与 Office 文件是微软未修改的原版。本项目不提供 Office 许可证，也不提供激活服务器。
