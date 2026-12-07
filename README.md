# Office LTSC 离线安装 ISO 制作工具

> 用 Rust 编写的小型工具，用来制作 **Office LTSC 2024 / 2021 / 2019** 的离线安装光盘：制作端通过微软官方 ODT 下载安装文件并打成 ISO；光盘里的安装向导让你在产品、组件、语言、架构之间做选择，一次装好，并可用官方的 `ospp.vbs` 配置 KMS 或输入密钥完成激活。

🌐 中文 · [English](#english) · [日本語](#日本語)

---

## 中文

### 特性

- **完全离线安装**：所有安装文件都在光盘内，安装过程不需要网络。
- **任意组合**：LTSC 2024/2021/2019；64 位与 32 位可同时放进一张光盘；约 95 种语言任选，主语言决定 Office 界面语言，其余作为语言包。
- **产品可选**：Office 专业增强版/标准版、Visio 专业版/标准版、Project 专业版/标准版。
- **一次安装**：一次调用安装全部所选产品（旧版是逐产品调用），支持排除组件（如 Access、Outlook、Skype for Business）。
- **激活**：只调用微软官方 `ospp.vbs`。界面可填写 KMS 服务器与端口、选择光盘内置的 GVLK 或手输 MAK，也可查看许可状态、清除 KMS 设置。**不包含任何破解手段，不内置任何服务器地址。**
- **三语界面**：中文、English、日本語，跟随系统语言。
- **小巧**：安装端 32 位约 470 KB、64 位约 540 KB，静态链接 CRT，干净的 Windows 上直接运行，无需任何运行时。

### 使用流程

1. 在联网的 Windows 10/11 x64 电脑上运行 **`OfficeIsoBuilder.exe`**。
2. 选择 LTSC 版本、架构、产品、语言与输出位置，点击“开始制作”。首次制作会下载约 4–8 GB（取决于架构数与语言数），之后会复用缓存。
3. 得到 `Office_LTSC_<年份>_<架构>_<语言数>langs_<build>.iso` 及同名 `.sha256` 文件。
4. 把 ISO 刻录到 U 盘/光盘，或在目标电脑上双击挂载（Windows 10/11 自带）。
5. 打开光盘，运行 `OfficeInstaller.exe`（32 位通用入口；64 位系统会自动转交 `OfficeInstaller64.exe`）。按提示选择产品、组件、语言、架构，勾选同意后点“一键安装”。
6. 安装完成后，可按需填写 KMS 服务器（端口默认 1688）并选择 GVLK 或输入 MAK 完成激活。

### 兼容性

| 项目 | 说明 |
|---|---|
| 制作端 | Windows 10/11 x64，需要网络 |
| 安装端 | Windows 10/11（含 LTSC）；32 位构建在 32/64 位系统均可运行 |
| Office 版本 | LTSC 2024、LTSC 2021、2019（批量授权版） |
| 架构 | x64、x86（同一张光盘可同时包含） |

### 从源码构建

需要 Rust 稳定版、VS Build Tools 与 Windows SDK（`rc.exe`），以及 `i686-pc-windows-msvc` 目标。

```powershell
rustup target add i686-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File src\build.ps1
```

产物在 `dist\`：`OfficeIsoBuilder.exe`、`installer\OfficeInstaller.exe`、`installer\OfficeInstaller64.exe`。

### 许可证

GPL-3.0-or-later。光盘里附带 GPL 全文（`LICENSE.txt`）。光盘内的 ODT 与 Office 安装文件是微软未修改的原版，版权归微软，再分发条件由使用者自行确认。

---

## English

### What it is

A small Rust toolchain that builds **offline installation ISOs for Office LTSC 2024 / 2021 / 2019**. The builder downloads the install payload through Microsoft's official Office Deployment Tool and packs it, the on-disc installer and a manifest into a UDF ISO. The on-disc wizard lets the user pick products, components, languages and architecture, installs everything in one run, and can activate Office through the official `ospp.vbs` with a KMS host and a GVLK or MAK key.

### Highlights

- Fully offline installation; nothing is downloaded on the target machine.
- LTSC 2024/2021/2019; x64 and x86 can share one disc; ~95 languages (first language becomes the Office UI language, the rest are language packs).
- One `setup.exe /configure` call installs every selected product; components can be excluded.
- Activation only through the official `ospp.vbs`; the UI accepts a KMS host/port and a GVLK (from the disc) or a manual MAK. No other activation mechanism is included.
- Tri-lingual UI (Chinese/English/Japanese) that follows the system language.
- Small: installer builds are ~470 KB (32-bit) and ~540 KB (64-bit), statically linked CRT, no runtime needed.

### Quick start

1. Run `OfficeIsoBuilder.exe` on an online Windows 10/11 x64 machine.
2. Choose LTSC version, architectures, products, languages and output; click “Build ISO”. The first build downloads 4–8 GB; later builds reuse the cache.
3. Write the ISO to a USB drive or mount it (double-click works on Windows 10/11).
4. From the disc run `OfficeInstaller.exe` (32-bit generic entry; on 64-bit systems it hands over to `OfficeInstaller64.exe`), walk the wizard and press “Install now”.
5. Optionally fill in the KMS host and a GVLK/MAK to activate after installation.

### Build from source

```powershell
rustup target add i686-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File src\build.ps1
```

Requires stable Rust, VS Build Tools and the Windows SDK (rc.exe). Artifacts land in `dist\`.

### License

GPL-3.0-or-later. The ODT and the Office payload inside the produced ISO are unmodified Microsoft binaries; their redistribution terms are the user's responsibility.

---

## 日本語

### 概要

**Office LTSC 2024 / 2021 / 2019 のオフライン インストール ISO** を作るための小さな Rust 製ツールです。作成ツールは Microsoft 公式の Office Deployment Tool でインストール ファイルをダウンロードし、インストーラーとマニフェストと共に UDF ISO にまとめます。ディスク内のウィザードで製品・コンポーネント・言語・アーキテクチャを選択し、1 回の操作でインストールできます。インストール後は公式 `ospp.vbs` で KMS ホストと GVLK/MAK を設定してライセンス認証できます。

### 特長

- 完全オフライン インストール（対象 PC では何もダウンロードしません）。
- LTSC 2024/2021/2019、x64 と x86 を同一ディスクに収録可能、約 95 言語（先頭の言語が Office の UI 言語になります）。
- 選択したすべての製品を 1 回の `setup.exe /configure` でインストール。コンポーネントの除外も可能。
- ライセンス認証は公式 `ospp.vbs` のみ。KMS ホスト/ポート、ディスク内の GVLK または手入力の MAK に対応。その他の認証手段は含みません。
- 中国語・英語・日本語の UI（システム言語に追従）。
- 軽量: インストーラーは 32 ビット約 470 KB、64 ビット約 540 KB。CRT を静的リンクし、ランタイム不要。

### 使い方

1. ネット接続された Windows 10/11 x64 で `OfficeIsoBuilder.exe` を実行します。
2. LTSC バージョン、アーキテクチャ、製品、言語、出力先を選び「ISO を作成」をクリックします（初回は 4〜8 GB をダウンロード、以降はキャッシュを再利用）。
3. 完成した ISO を USB メモリに書き込むか、Windows 10/11 でダブルクリックしてマウントします。
4. ディスク内の `OfficeInstaller.exe` を実行し（64 ビット環境では自動的に `OfficeInstaller64.exe` へ引き継ぎ）、ウィザードに従って「インストール開始」を押します。
5. 必要に応じて KMS ホストと GVLK/MAK を入力し、ライセンス認証を行います。

### ソースからのビルド

```powershell
rustup target add i686-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File src\build.ps1
```

安定版 Rust、VS Build Tools、Windows SDK（rc.exe）が必要です。成果物は `dist\` に出力されます。

### ライセンス

GPL-3.0-or-later。ISO 内の ODT と Office インストール ファイルは Microsoft の未改変バイナリであり、再配布条件は利用者の責任で確認してください。

---

## 项目结构 | Repository layout

```
src/                  Rust 工作区（builder / installer / core / iso / winui）
docs/                 设计与开发文档、验证记录
2024/                 旧版成品与已下载安装源（保留备查）
scripts/              开发与 VM 测试脚本
dist/                 构建产物（不入库）
```
