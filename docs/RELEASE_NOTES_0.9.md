# 0.9 build

This is the **0.9** release of the rewritten Office LTSC offline ISO toolchain. It was originally published as the `beta` pre-release and has been renamed to 0.9. The core loop has been exercised in a clean Windows virtual machine (builder → ISO → offline install), but the release checklist is not complete yet. Treat it as a test build.

## What is included

- `OfficeIsoBuilder.exe` — the online builder wizard. It downloads Office through the official Office Deployment Tool, verifies the Microsoft signature, and produces a UDF ISO plus a `.sha256` file.
- `OfficeInstaller.exe` — 32-bit on-disc installer entry point. On 64-bit Windows it hands over to the 64-bit build.
- `OfficeInstaller64.exe` — 64-bit on-disc installer.
- `LICENSE.txt` — GPL v3 (SPDX: `GPL-3.0`).
- `SHA256SUMS.txt` — SHA-256 hashes of the files above.

The installer binaries are embedded inside the builder; you do not need to download them separately to make an ISO.

## Verified so far

- Builder → ISO → offline install loop for LTSC 2024, 2021 and 2019 (read-only disc, network disconnected, build version locked).
- One `setup.exe /configure` call installs Office, Visio and Project together; components and language packs follow the selection.
- Activation only uses Microsoft's own `ospp.vbs` (GVLK or MAK, KMS host/port supplied by the user). No built-in KMS address, no crack, no emulator.
- 11 UI languages (zh-CN, zh-TW, en, ja, ko, de, fr, es, pt, ru, it), selected from the system UI language.
- Installer binaries are under 1 MB each and need no external runtime (CRT statically linked).

## Known limitations of this 0.9 build

- The executables are **not code-signed**. Windows may show an "unknown publisher" warning on first run.
- Double-clicking the disc drive depends on each Windows version's AutoPlay policy. The visible `OfficeInstaller.exe` on the disc root is always available as a fallback.
- No in-app update check yet (added in 1.0).
- A small number of test cases (manual AutoPlay observation, unsigned-prompt observation, download-cancel edge cases, low-disk error path) are still pending.
- Please use the Wiki for the full guide: <https://github.com/ituff/Office-Offline-ISO/wiki>.

## Legal

Office installation files and the Office Deployment Tool inside a generated ISO are unmodified Microsoft binaries. You must have appropriate licenses and the right to redistribute them. This project does not provide Office licenses or activation servers.
