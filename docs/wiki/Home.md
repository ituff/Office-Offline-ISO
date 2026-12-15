# Office LTSC Offline ISO Builder

[中文版](Home-zh-CN.md) · [Repository](https://github.com/ituff/Office-Offline-ISO) · [Download 1.1](https://github.com/ituff/Office-Offline-ISO/releases/latest) · [0.9 notes](https://github.com/ituff/Office-Offline-ISO/releases/tag/v0.9.0)

> **Status:** `1.1` stable (the former `beta` pre-release has been renamed to `0.9`). The builder → ISO → offline install loop has been verified in a clean Windows VM for LTSC 2024, 2021 and 2019. A few release checks are still pending; see [Known limitations](#known-limitations).

## What this app does

It is a small Rust toolchain with **two programs**:

1. **`OfficeIsoBuilder.exe` (online machine)** — a wizard that downloads Office LTSC installation files through Microsoft's official Office Deployment Tool (ODT), verifies the Microsoft signature, embeds the installer, writes a `manifest.xml`, packs a UDF ISO and produces a `.sha256` file.
2. **`OfficeInstaller.exe` / `OfficeInstaller64.exe` (on the disc)** — an offline wizard that reads the manifest, lets you choose products, components, languages and architecture, installs everything with **one** `setup.exe /configure` call, and optionally configures activation through Microsoft's own `ospp.vbs`.

Supported content:

- Office LTSC **2024 / 2021 / 2019** volume editions (one LTSC version per disc).
- **x64 and x86** payloads; both can be included on the same ISO.
- About **95 Office languages**. The first selected language becomes the Office UI language; the rest are language packs.
- Six suites per year: Office Professional Plus / Standard, Visio Professional / Standard, Project Professional / Standard. Components (e.g. Access, Outlook, Skype for Business) can be excluded.
- **11 UI languages** for the wizards themselves: zh-CN, zh-TW, en, ja, ko, de, fr, es, pt, ru, it — chosen from the system UI language.
- Activation accepts a KMS host/port plus either an on-disc GVLK or a manually entered MAK. **No built-in KMS address, no crack, no emulator.**

## Why it exists

The previous project was a fixed-configuration PowerShell script:

- It could only make one ISO: LTSC 2024, 64-bit, five products, three languages.
- Product and language lists were hard-coded in two places and had to be edited in sync.
- Installation called `setup.exe /configure` once **per product**, which was slow and fragile.
- The GUI was .NET Framework WinForms, and the build script was tied to one machine layout.

This rewrite turns it into a general tool:

- **One disc, many choices** — the ISO manifest is the installer's only data source. Change the manifest and the UI changes; no installer rebuild needed.
- **Truly offline target** — the installer has no network code; the CRT is statically linked, so a clean Windows install runs it without extra runtimes (~598 KB / ~686 KB).
- **One installation call** — all selected products, languages and exclusions go into a single ODT configuration.
- **Safe activation boundary** — only `ospp.vbs` is invoked, with values supplied by the user.
- **Maintainable** — native Win32 controls through the `windows` crate, no UI framework, 11 languages, DPI-aware layout.

## How to use

### Step 1 — Build an ISO (needs internet)

1. Download `OfficeIsoBuilder.exe` from [Releases](https://github.com/ituff/Office-Offline-ISO/releases/latest) and run it on Windows 10/11 x64. Later, use **Check updates** in the footer (or in the About window) to check GitHub for the latest version, download it through the built-in mirror, verify it and install with one click; the welcome page can clear the cache with one click.
2. **Welcome**: check network / disk space / cache / ODT; optionally change the cache directory.
3. **Version**: pick LTSC 2024/2021/2019, a build (default: latest) and one or both architectures.
4. **Products**: decide which suites appear in the on-disc installer and which are checked by default. This does not change the ISO size.
5. **Languages**: search or use presets (简体中文 / 繁體 / English / 日本語 / 中英日); reorder the selected list — item 1 is the Office UI language.
6. **Output**: set volume label, output directory and file name.
7. **Summary**: review, then press **Start**. The first download is about 4–8 GB; later builds reuse the cache.
8. **Done**: copy the ISO plus its `.sha256` to a USB stick / disc, or mount the ISO on the target machine.

| Builder: products | Builder: languages | Build complete |
|:---:|:---:|:---:|
| ![Builder products](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/builder-products.png) | ![Builder languages](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/builder-languages.png) | ![Build done](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/builder-done.png) |

### Step 2 — Install from the disc (no network needed)

1. Open the disc root and run **`OfficeInstaller.exe`**. On 64-bit Windows it hands over to `OfficeInstaller64.exe` automatically.
2. **Environment check**: system architecture, already-installed Office, running Office processes, free disk space, disc contents.
3. **Products** → **Components** → **Languages** → **Architecture** → **Confirmation**. The wizard disables invalid choices and explains why (e.g. architecture locked to an existing Office install).
4. On the confirmation page, read the license declaration and tick **I agree**; only then is **Install now** enabled.
5. Installation runs the ODT with an explicit `SourcePath`, so it never falls back to downloading from the CDN. A result page shows the exit code and log path.

| Installer: products | Confirmation and activation | Install complete |
|:---:|:---:|:---:|
| ![Installer products](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/installer-products.png) | ![Confirmation](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/installer-confirm.png) | ![Install done](https://raw.githubusercontent.com/ituff/Office-Offline-ISO/master/docs/screenshots/installer-result.png) |

### Step 3 — Activate (optional)

On the result page you can:

- enter your organisation's **KMS host** and port (default `1688`);
- use the on-disc **GVLK** for the selected product, or tick it off and type a **MAK**;
- press **Activate**, then **View licence status** or **Clear KMS settings**.

The app only calls `cscript ospp.vbs` with `/inpkey`, `/sethst`, `/setprt`, `/act`, `/dstatusall` and `/remhst`. Screenshots use the placeholder `kms.example.com`; the product contains no real server address.

## Build from source

```powershell
rustup target add i686-pc-windows-msvc
powershell -ExecutionPolicy Bypass -File src\build.ps1
```

Requires stable Rust (CI pins 1.96.0), VS Build Tools and the Windows SDK (`rc.exe`). Output goes to `dist\`. Pushing a `v*` tag (e.g. `v1.1.0`) runs the GitHub Actions workflow, which builds, tests, packages and publishes the release.

## Known limitations

- Executables are **not code-signed**; Windows may show an "unknown publisher" warning on first run.
- Double-clicking the disc drive depends on Windows AutoPlay policy. The visible `OfficeInstaller.exe` on the disc root is the reliable fallback.
- Manual observation of AutoPlay and of the unsigned-prompt, plus download-cancel / low-disk error-path tests, are still pending.
- One ISO holds one LTSC version; volume licensing and redistribution of Microsoft binaries remain the user's responsibility.

## License

GPL v3 (SPDX: `GPL-3.0`). The ODT and Office files inside a generated ISO are unmodified Microsoft binaries. This project provides no Office licence and no activation server.
