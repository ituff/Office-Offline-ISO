# Office LTSC Offline ISO Builder

[![Build and publish release](https://github.com/ituff/Office-Offline-ISO/actions/workflows/release.yml/badge.svg)](https://github.com/ituff/Office-Offline-ISO/actions/workflows/release.yml)

> 中文 · [English](#english) · [日本語](#日本語)
>
> Full guide with screenshots: [Wiki](https://github.com/ituff/Office-Offline-ISO/wiki) · Current build: `1.1` (previous: `0.9`, originally beta)

---

## 中文

一个用 Rust 编写的小工具集，用来制作 **Office LTSC 2024 / 2021 / 2019 的离线安装 ISO**。制作端通过微软官方 ODT 下载安装文件并打成 UDF 光盘；光盘里的安装向导让你在产品、组件、语言、架构之间做选择，一次装好，并可用官方 `ospp.vbs` 配置 KMS 或输入密钥。

### 截图

| 制作端：选择产品 | 制作端：选择语言 | 制作完成 |
|:---:|:---:|:---:|
| ![制作端产品](docs/screenshots/builder-products.png) | ![制作端语言](docs/screenshots/builder-languages.png) | ![制作完成](docs/screenshots/builder-done.png) |

| 安装端：选择产品 | 确认与激活设置 | 安装完成 |
|:---:|:---:|:---:|
| ![安装端产品](docs/screenshots/installer-products.png) | ![确认页](docs/screenshots/installer-confirm.png) | ![安装完成](docs/screenshots/installer-result.png) |

### 特性

- **完全离线安装**：安装文件都在光盘内，目标电脑不需要联网。
- **任意组合**：LTSC 2024/2021/2019；x64 与 x86 可同时放进一张光盘；约 95 种语言任选，第一项决定 Office 界面语言。
- **产品可选**：Office 专业增强版/标准版、Visio 专业版/标准版、Project 专业版/标准版；一次调用安装全部所选产品，可排除组件。
- **激活**：只调用微软官方 `ospp.vbs`，可填写 KMS 服务器与端口、选择光盘内置 GVLK 或手输 MAK；**不包含任何破解手段，不内置服务器地址**。
- **多语言界面**：11 种界面语言（简中、繁中、英、日、韩、德、法、西、葡、俄、意），跟随系统语言。
- **自动更新**：制作端检查 GitHub 最新 Release，可经镜像加速下载并校验 SHA-256 后一键安装重启。
- **一键清理缓存**：欢迎页可一键清理已下载的 Office 缓存、ODT 与日志，并显示释放的空间。
- **小巧**：安装端 32 位约 598 KB、64 位约 686 KB，静态链接 CRT，干净 Windows 上无需运行时。

### 使用流程

1. 从 [Releases](https://github.com/ituff/Office-Offline-ISO/releases) 下载 `OfficeIsoBuilder.exe`，在联网的 Windows 10/11 x64 上运行。
2. 在向导里选择版本、build、架构、产品、语言和输出位置，点击「开始制作」。首次会下载约 4–8 GB，之后复用缓存。
3. 得到 ISO 及同名 `.sha256`。把 ISO 刻录/写入 U 盘，或在目标电脑上双击挂载。
4. 打开光盘，运行 `OfficeInstaller.exe`（64 位系统会自动转交 `OfficeInstaller64.exe`）。选择产品、组件、语言、架构，勾选同意后点「一键安装」。
5. 安装后可在结果页填写 KMS 服务器并选择 GVLK/MAK 完成激活。

### 从源码构建

需要 Rust 稳定版、VS Build Tools 与 Windows SDK（`rc.exe`），以及 32 位目标：

```powershell
rustup target add i686-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File src\build.ps1
```

产物在 `dist\`。推送 `v*` 标签（如 `v1.1.0`）会通过 GitHub Actions 自动构建并发布；原 `beta` 预发布已更名为 `0.9`（`v0.9.0`）。

### 许可证与说明

GPL v3（SPDX: `GPL-3.0`）。光盘内的 ODT 与 Office 安装文件是微软未修改的原版，版权归微软，再分发条件由使用者自行确认。本项目不提供 Office 许可证，也不内置任何激活服务器。

---

## English

A small Rust toolchain that builds **offline installation ISOs for Office LTSC 2024 / 2021 / 2019**. The online builder downloads the payload with Microsoft's official Office Deployment Tool and writes a UDF image. The on-disc wizard lets you pick products, components, languages and architecture, installs everything in one run, and can configure activation through the official `ospp.vbs`.

### Screenshots

| Builder: products | Builder: languages | Build complete |
|:---:|:---:|:---:|
| ![Builder products](docs/screenshots/builder-products.png) | ![Builder languages](docs/screenshots/builder-languages.png) | ![Build done](docs/screenshots/builder-done.png) |

| Installer: products | Confirmation and activation | Install complete |
|:---:|:---:|:---:|
| ![Installer products](docs/screenshots/installer-products.png) | ![Confirmation](docs/screenshots/installer-confirm.png) | ![Install done](docs/screenshots/installer-result.png) |

### Highlights

- **Fully offline installation** — all files live on the disc; the target machine needs no network.
- **Any combination** — LTSC 2024/2021/2019; x64 and x86 on one disc; about 95 languages, the first one becomes the Office UI language.
- **Product choice** — Office Pro Plus/Standard, Visio Pro/Standard, Project Pro/Standard; one `setup.exe /configure` call installs everything, with optional component exclusions.
- **Activation** — only Microsoft's `ospp.vbs`: KMS host/port plus an on-disc GVLK or a manually entered MAK. No crack, no bundled server address.
- **11 UI languages** — zh-CN, zh-TW, en, ja, ko, de, fr, es, pt, ru, it, selected from the system UI language.
- **Self-update** — the builder checks GitHub for the latest release, downloads it through the built-in mirror, verifies SHA-256 and installs with one click.
- **One-click cache cleanup** — clear cached Office files, ODT and logs from the welcome page and see how much space was freed.
- **Small** — installer builds are ~598 KB (32-bit) and ~686 KB (64-bit), with a statically linked CRT and no runtime dependency.

### Quick start

1. Download `OfficeIsoBuilder.exe` from [Releases](https://github.com/ituff/Office-Offline-ISO/releases) and run it on an online Windows 10/11 x64 machine.
2. Pick version, build, architectures, products, languages and output, then start the build. The first run downloads 4–8 GB; later runs reuse the cache.
3. You get an ISO and a `.sha256` file. Burn it to USB/disc or double-click to mount it on the target machine.
4. Run `OfficeInstaller.exe` from the disc (handed over to `OfficeInstaller64.exe` on 64-bit Windows), make your selections, accept the license and press "Install now".
5. Optionally configure KMS and a GVLK/MAK on the result page.

### Build from source

```powershell
rustup target add i686-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File src\build.ps1
```

Artifacts land in `dist\`. Pushing a `v*` tag (e.g. `v1.1.0`) builds and publishes a release through GitHub Actions; the former `beta` pre-release is now `0.9` (`v0.9.0`).

### License

GPL v3 (SPDX: `GPL-3.0`). The ODT and Office payload inside a generated ISO are unmodified Microsoft binaries; redistribution conditions are the user's responsibility. This project provides no Office license and no activation server.

---

## 日本語

**Office LTSC 2024 / 2021 / 2019 のオフライン インストール ISO** を作る小さな Rust 製ツールです。作成ツールは公式 ODT でインストール ファイルをダウンロードし、UDF ISO にまとめます。ディスク内のウィザードで製品・コンポーネント・言語・アーキテクチャを選び、1 回の操作でインストールできます。認証は公式 `ospp.vbs` のみです。

### スクリーンショット

| 作成ツール：製品 | 作成ツール：言語 | 作成完了 |
|:---:|:---:|:---:|
| ![作成製品](docs/screenshots/builder-products.png) | ![作成言語](docs/screenshots/builder-languages.png) | ![作成完了](docs/screenshots/builder-done.png) |

| インストーラー：製品 | 確認と認証設定 | インストール完了 |
|:---:|:---:|:---:|
| ![導入製品](docs/screenshots/installer-products.png) | ![確認](docs/screenshots/installer-confirm.png) | ![導入完了](docs/screenshots/installer-result.png) |

### 特長

- **完全オフライン**：インストール ファイルはすべてディスク内にあり、対象 PC はネットワーク不要です。
- **任意の組み合わせ**：LTSC 2024/2021/2019、x64 と x86 を同一ディスクに収録、約 95 言語（先頭の言語が UI 言語）。
- **製品選択**：Office / Visio / Project の各エディションを 1 回の `setup.exe /configure` でインストール。コンポーネント除外も可能。
- **認証**：公式 `ospp.vbs` のみ。KMS ホスト/ポートと、ディスク内 GVLK または手入力 MAK に対応。クラックや組み込みサーバーは含みません。
- **11 言語 UI**：簡体字、繁体字、英、日、韓、独、仏、西、葡、露、伊。システム言語に追従します。
- **自動更新**：GitHub の最新リリースを確認し、ミラーで高速ダウンロード、SHA-256 検証後にワンクリックでインストール・再起動します。
- **ワンクリックでキャッシュ削除**：ようこそ画面から Office キャッシュ・ODT・ログを一括削除し、解放容量を表示します。
- **軽量**：インストーラーは 32 ビット約 598 KB、64 ビット約 686 KB。CRT を静的リンクし、ランタイム不要です。

### 使い方

1. [Releases](https://github.com/ituff/Office-Offline-ISO/releases) から `OfficeIsoBuilder.exe` をダウンロードし、ネット接続のある Windows 10/11 x64 で実行します。
2. バージョン、build、アーキテクチャ、製品、言語、出力先を選び「作成開始」を押します。初回は 4〜8 GB をダウンロードし、以降はキャッシュを再利用します。
3. ISO と `.sha256` が生成されます。USB/ディスクに書き込むか、対象 PC でマウントします。
4. ディスクの `OfficeInstaller.exe` を実行し（64 ビットでは自動で 64 ビット版へ引き継ぎ）、選択・同意後に「インストール開始」を押します。
5. 完了画面で必要に応じて KMS と GVLK/MAK を設定できます。

### ソースからビルド

```powershell
rustup target add i686-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File src\build.ps1
```

成果物は `dist\` に出力されます。`v*` タグ（例：`v1.1.0`）をプッシュすると GitHub Actions がビルドとリリースを行います。旧 `beta` プレリリースは `0.9`（`v0.9.0`）に改名されました。

### ライセンス

GPL v3（SPDX: `GPL-3.0`）。生成した ISO 内の ODT と Office ファイルは Microsoft の未改変バイナリであり、再配布条件は利用者の責任です。本プロジェクトはライセンスや認証サーバーを提供しません。
