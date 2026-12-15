# AGENT.md — Office LTSC 离线安装 ISO 项目

> 面向 AI 编码代理的项目说明。最后核对时间：2026-12-04

## 项目定位与当前状态

项目正在从"固定配置的一键脚本"改造成 **Office LTSC 离线安装 ISO 制作工具**，由两个程序组成：

- **制作端**：选择 LTSC 版本、build、架构、语言，通过 ODT 下载安装文件，把安装端程序、安装文件、ODT 和清单文件打成 ISO。
- **安装端**：在挂载的光盘里离线运行，用户选择产品、组件、语言、架构后一键安装，并可设置 KMS 服务器和密钥执行激活。

**当前状态（2026-12-15）：阶段 0 主体、阶段 1（M1）、阶段 2、阶段 3 主体已完成；已迁移到 GitHub 新结构。原 `beta` 预发布更名为 `0.9`（`v0.9.0`），1.0 已由 `1.1`（`v1.1.0`）取代并从 GitHub 删除，打 `v*` 标签走 Actions 发布。** 用户已授权开工并多次要求继续。已完成并有实测记录：

- 安装端：五步向导（产品/组件/语言/架构/确认）、环境检测、一次 `/configure` 安装、结果页、ospp.vbs 激活区、关于页（二维码）；VM 端到端安装退出码 0。
- 制作端：九页向导、ODT 获取（链信任 + 发布者必须 Microsoft）、构建解析、双架构下载、硬链接暂存、清单生成、UDF ISO、SHA-256、缓存管理。
- **界面（2026-12-07 重做，12-08 收尾）**：两个程序共用 `officeiso-winui` 的视觉层——`theme.rs` 定义颜色与语义文字角色，页头有主色竖条和三态步骤条，内容放在圆角白卡片里，按钮与进度条自绘。制作端 8 页、安装端 8 页全部重排并逐页截图验收（125% 缩放）。收尾修掉单选组双勾（`Window::select_radio`）、GVLK/MAK 改复选框、版本页控件 id 重号（`add_control` 加 debug 断言）；新增 `OFFICEISO_DPI` 覆盖缩放用于 QA。
- **多语言（2026-12-08）**：界面语言 11 种（简中/繁中/英/日/韩/德/法/西/葡/俄/意），跟随系统 LANGID 自动选择。zh/en/ja 内联在 `loc()` 调用点，其余八种放在 `officeiso-core/src/i18n`，以英文原文为键、缺行回退英文，加语言＝加一列。ISO 清单仍是三语（`UiLanguage::MANIFEST`），格式未变。制作端 31 条流水线日志一并本地化。逐页截图复核过 de/ru/ko/zh-tw/fr/es/pt/it；确认页主按钮 140→184 px 以容纳 `Installer maintenant`。
- **闭环已验证**：管线产出的 4.11 GB ISO 在 VM 里只读光盘安装成功（TC-11/TC-04 实质内容）。
- 宿主侧安全复核：`--selftest`（32/64 位）通过，生成的 `install.xml` 内容正确，全程未执行 `setup.exe`。
- **VM 逐页验收已完成（2026-12-08）**：`scripts/vm-wizard-shots.ps1`（宿主侧手工运行）把安装器和 `manifest.xml` 推进 guest，用 `ONLOGON + /RL HIGHEST` 计划任务按页启动向导，guest 内 `CopyFromScreen` 截图回传，7 页全部拿到。查出的问题：窗口用 `CW_USEDEFAULT` 定位，每次启动往下漂，1024×768 上「上一步/下一步」整行被任务栏挡住；已改为按工作区居中并收窄（`Window::new`），页脚和卡片高度改由 `client_height()` 推导。确认页的 MAK 输入框在 VM 里确实是灰底禁用态。
- **自动更新（2026-12-15，1.0）**：制作端启动时后台检查 GitHub Releases（API 直连 → 镜像 API → Atom → 镜像 Atom），页脚「检查更新」按钮在发现新版本时显示「发现新版本 x.y.z」，关于窗口也有入口。更新窗口默认经 `jscdn.msone.top` 加速下载 `OfficeIsoBuilder.exe`（失败回退直连），用同一 Release 的 `SHA256SUMS.txt` 校验 SHA-256，确认后复制自身为 `updates\updater-helper.exe` 以 `--apply-update` 替换并重启。实测：检查 + 镜像下载 2.8 MB + 校验通过。
- **1.1（2026-12-15）**：更新窗口不再显示镜像域名（文案只写「使用镜像加速下载」）；欢迎页新增「清理缓存」一键删除 `cache`/`staging`/`odt`/`logs` 并显示释放空间；修复更新窗口开始下载时重绘导致的 RefCell 重入 panic（改为状态快照重绘）。
- 剩余：0.7（双击盘符人工确认）、0.12（未签名提示）；TC-13/14、4.1/4.2 错误路径等发布前收尾。

开工前必读：

- `docs/DESIGN.md` — 设计文档：架构、ISO 布局、清单格式、两个程序的详细设计、已核实的事实、决策记录。
- `docs/DEVELOPMENT.md` — 开发计划：环境、阶段任务、测试环境、测试用例、需要用户配合的事项、进度（§10）。
- `docs/SPIKE-RESULTS.md` — 阶段 0 与后续验证的全部实测结论（含坑）。

## 不可动摇的约束

这些是用户的决定或已验证的技术前提，不要自行更改。

- **在用户明确允许之前不开工。** 不写程序、不建虚拟机、不做技术验证。用户在 2026-12-04 两次强调了这一点。
- **全部用 Rust，不用 .NET。** 本机装有 .NET SDK，不要用。
- **开启静态链接 CRT。** 否则程序依赖 `VCRUNTIME140.dll`，干净的 Windows 上跑不起来。
- **界面用系统原生的 Win32 控件**，通过微软的 `windows` 库调用。不引入 Slint 等界面框架。
- **安装端同时提供 32 位和 64 位两个构建。** `OfficeInstaller.exe` 是 32 位构建，作为通用入口；`OfficeInstaller64.exe` 是 64 位构建。两者功能对等。
- **清单文件是安装端唯一的数据来源。** 安装端程序里不写死任何版本、产品、语言。
- **项目以 GPL-3.0 开源。** 新增依赖必须与 GPL-3.0 兼容。
- **激活只调用微软官方的 `ospp.vbs`。** 不内置任何 KMS 服务器地址，不包含仿真程序，不做任何破解。测试用的主机地址只存在于 `docs/DEVELOPMENT.md` 的测试参数里，不得进入产品、示例、截图和面向用户的文档。
- **绝不在这台宿主机上安装 Office。** 真实的安装、卸载、激活只在 `OfficeIso-Test-` 开头的临时虚拟机里进行。
- **不碰 `D:\VMachines\` 下已有的虚拟机和虚拟交换机。**

## 目录结构

```
Office Offline ISO/
├── agent.md                         本文件
├── README.md                        三语项目说明
├── LICENSE                          GPL-3.0（仅第 3 版）
├── .github/workflows/release.yml    v* 标签的编译与发布
├── docs/
│   ├── DESIGN.md                    设计文档
│   ├── DEVELOPMENT.md               开发计划与进度
│   ├── SPIKE-RESULTS.md             实测记录
│   ├── RELEASE_NOTES.md             当前（1.0）发布说明
│   ├── RELEASE_NOTES_0.9.md         0.9（原 beta）发布说明
│   ├── screenshots/                 README/Wiki 共用截图
│   └── wiki/                        Wiki 中英文页面源文档
├── scripts/                         开发与 VM 测试脚本
├── src/                             Rust 工作区（core / iso / winui / installer / builder）
│   ├── .cargo/config.toml           静态 CRT 配置
│   ├── build.ps1                    一条龙构建
│   └── crates/
└── dist/                            构建产物（不入库）
```

`2024/` 是本机保留的旧版数据与回归源，已由 `.gitignore` 排除，不属于仓库。

## 开发环境速查

- Rust 稳定版 1.96.0，默认目标 `x86_64-pc-windows-msvc`。32 位目标需要 `rustup target add i686-pc-windows-msvc`。
- 本机没有 Visual Studio 集成开发环境，但装有 VS Build Tools 2022 和 Windows SDK 10.0.26100，链接器和资源编译器 `rc.exe` 都在。查 VS 产品时 `vswhere` 要加 `-products '*'`，否则看不到 Build Tools。
- Cargo 缓存在 `D:\cache\.cargo`，`windows`、`reqwest` 等依赖已有缓存，加 `--offline` 可以离线编译。
- 网络情况：微软文档站、微软下载 CDN、crates.io 的索引访问很快；crates.io 的文件下载很慢；`raw.githubusercontent.com` 连不上。读微软文档直接用 `learn.microsoft.com`。
- PowerShell 5.1 从标准输入读脚本时不能含中文路径，要把脚本写成文件并把路径作为参数传入。
- 在 Git Bash 里 `$TEMP` 是 `/tmp`，传给 Windows 程序的路径要用 `cygpath -w` 转换。

## 关键外部资源（2026-12-04 核实）

- ODT 官方直链：`https://officecdn.microsoft.com/pr/wsus/setup.exe`，指向最新版，下载后要校验微软签名。
- 版本历史接口：`https://clients.config.office.net/releases/v1.0/OfficeReleases`，未正式文档化，失败时要降级为只用最新版。
- 微软文档的旧路径 `/microsoft-365-apps/deployoffice/...` 已经失效，新路径是 `/en-us/microsoft-365-apps/deploy/...` 和 `/en-us/office/ltsc/<年份>/...`。完整的来源列表见 `docs/DESIGN.md` 第 12 节。
- 批量激活的官方脚本说明：`https://learn.microsoft.com/en-us/office/volume-license-activation/tools-to-manage-volume-activation-of-office`。

## 测试环境速查

- Hyper-V 已启用，`hsiao` 已在 Hyper-V Administrators 组；开工前用 `Get-VM` 确认当前会话可用。
- 测试用系统镜像在 `D:\VMachines\OfficeIso-Test\iso\`（已从 OneDrive 软件库复制到本地）。
- 临时虚拟机只建在 `D:\VMachines\OfficeIso-Test\` 下；目前只有 `OfficeIso-Test-W11`，第二台 W10 LTSC 2021 已于 2026-12-09 按用户指示删除。

## 工作方式

- 文档用中文；代码标识符和注释用英文；用户可见的文字走多语言字符串表（zh/en/ja 内联，其余八种走 `officeiso-core::i18n`）。
- 有新发现或设计变更，先改 `docs/DESIGN.md`，再调整 `docs/DEVELOPMENT.md` 的任务。
- 每完成一项任务，更新 `docs/DEVELOPMENT.md` 第 10 节的进度。
- 阶段 0 的每项验证结论写进 `docs/SPIKE-RESULTS.md`，并回填设计文档第 14 节。
- 需要用户提供或确认的事项记在 `docs/DEVELOPMENT.md` 第 9 节，及时更新。

## 发布流程

- 推送 `v*` 标签（如 `v1.0.0`）触发 `.github/workflows/release.yml`：Windows runner 上固定 Rust 1.96.0，跑 fmt/clippy/测试、双架构安装端、制作端与自检，打包后创建或更新对应 Release（带 `-` 的标签为预发布，其余标记为 latest）。`v0.9*` 使用 `docs/RELEASE_NOTES_0.9.md`，其余使用 `docs/RELEASE_NOTES.md`。
- 发布说明在 `docs/RELEASE_NOTES.md`（0.9 归档在 `docs/RELEASE_NOTES_0.9.md`）；用户-facing 的 Wiki 页面源文档在 `docs/wiki/`，截图在 `docs/screenshots/`。
