# 1.1 build

Office Offline ISO **1.1.0** — supersedes the 1.0 release.

## What's new in 1.1

- **One-click cache cleanup** — the welcome page now has a **Clear cache** button next to the cache size. One click removes the builder-managed cache folders (`cache`, `staging`, `odt`, `logs`) and reports how much space was freed; other files in the chosen cache folder are untouched.
- **Cleaner update window** — the update dialog no longer displays the mirror domain; the accelerated download option is simply labelled **Accelerate downloads with the mirror**.
- **Self-update fixes** — the update window now redraws from a state snapshot, avoiding a re-entrant UI panic when starting a download.

## Included from 1.0

- **In-app update check** — the builder checks GitHub for the latest release at start-up and from the **Check updates** button in the footer (also available in the About window).
- **Accelerated download** — downloads use the built-in GitHub mirror by default (toggleable), fall back to the direct GitHub URL when the mirror fails, and are verified against the release's `SHA256SUMS.txt` before installing.
- **One-click install and restart** — after a verified download the builder replaces itself through a small helper process and restarts the new version.
- **Version history** — 1.1 (current), 0.9 (formerly `beta`); the 1.0 release has been withdrawn.

## What is included

- `OfficeIsoBuilder.exe` — the online builder wizard. It downloads Office through the official Office Deployment Tool, verifies the Microsoft signature, and produces a UDF ISO plus a `.sha256` file.
- `OfficeInstaller.exe` — 32-bit on-disc installer entry point. On 64-bit Windows it hands over to the 64-bit build.
- `OfficeInstaller64.exe` — 64-bit on-disc installer.
- `LICENSE.txt` — GPL v3 (SPDX: `GPL-3.0`).
- `SHA256SUMS.txt` — SHA-256 hashes of the files above.

The installer binaries are embedded inside the builder; you do not need to download them separately to make an ISO.

## Verified

- Builder → ISO → offline install loop for LTSC 2024, 2021 and 2019 (read-only disc, network disconnected, build version locked).
- One `setup.exe /configure` call installs Office, Visio and Project together; components and language packs follow the selection.
- Activation only uses Microsoft's own `ospp.vbs` (GVLK or MAK, KMS host/port supplied by the user). No built-in KMS address, no crack, no emulator.
- 11 UI languages (zh-CN, zh-TW, en, ja, ko, de, fr, es, pt, ru, it), selected from the system UI language.
- Installer binaries are under 1 MB each and need no external runtime (CRT statically linked).
- Update check, mirrored download, `SHA256SUMS.txt` verification and self-replace exercised against the GitHub releases of this repository.

## Known limitations

- The executables are **not code-signed**. Windows may show an "unknown publisher" warning on first run.
- Double-clicking the disc drive depends on each Windows version's AutoPlay policy. The visible `OfficeInstaller.exe` on the disc root is always available as a fallback.
- A small number of test cases (manual AutoPlay observation, unsigned-prompt observation, download-cancel edge cases, low-disk error path) are still pending.
- If the builder is stored in a write-protected folder, the self-replace step cannot complete and the downloaded file has to be run manually.
- Please use the Wiki for the full guide: <https://github.com/ituff/Office-Offline-ISO/wiki>.

## Legal

Office installation files and the Office Deployment Tool inside a generated ISO are unmodified Microsoft binaries. You must have appropriate licenses and the right to redistribute them. This project does not provide Office licenses or activation servers.
