# Packaging evidence (M3)

- Date: 2026-11-21, updated 2026-12-06
- Status: **partially Windows-validated.** `v1.0.0-rc.7` installs over the
  previous build, self-tests, launches, and completed a real system-audio
  session on the owner PC (see below). Clean-profile install/uninstall,
  portable ZIP, microphone, 30-minute soak, and the overlay/DPI matrix items
  are still open.

## Artifacts configured

- `packaging/nsis/livelinguist.nsi` — per-user NSIS installer (no admin), Start
  Menu/Desktop shortcuts, uninstall registry entries, payload from
  `dist/windows`.
- `packaging/packager.json` — cargo-packager alternative (`formats: ["nsis"]`,
  currentUser install mode).
- `scripts/build-windows.ps1` — Rust core, Bun-compiled UI, assets, NSIS,
  portable ZIP.
- `scripts/package-portable.sh` — Linux-side ZIP assembly from an existing
  `dist/windows` payload (inspection only).
- `.github/workflows/release.yml` — Windows runner builds and attaches the
  installer/ZIP to a tag release.

## Checks performed

```bash
python3 -m json.tool packaging/packager.json >/dev/null   # pass
bash -n scripts/package-portable.sh                       # pass
```

## Required Windows acceptance (pending)

- Clean Windows 11 23H2+ install, launch, microphone permission (no admin),
  upgrade, uninstall.
- Portable ZIP unpack/run.
- WASAPI loopback over a real call/video, 30-min soak with xrun = 0.
- Win32 overlay over full-screen video, focus retention, drag, 100/125/150% DPI,
  multi-monitor.
- No models bundled; first-run download prompt contacts Hugging Face.

These are **not claimed** on Linux. Run `scripts/build-windows.ps1` on the
dual-boot Windows side, then record the results here.

## Windows acceptance progress (`v1.0.0-rc.7`, 2026-12-06)

Confirmed on the owner PC (Windows 11 Pro 10.0.26300, Ryzen 9 3900X, RTX 5060
Ti, one 2560x1080 display):

- Setup.exe SHA-256 matches `SHA256SUMS.txt`; silent install over the previous
  build; Installed apps reports `1.0.0-rc.7`.
- Installed `livelinguist.exe` self-test returns `gpuix ok, core ok`.
- Real YouTube playback captured through WASAPI loopback: live captions,
  click-to-simplify, overlay, expanded transcript, summary, and export.
- No admin rights used; models were reused from
  `%LOCALAPPDATA%\LiveLinguist\models`.

Still open from the list above: clean-profile install and uninstall (this run
was an upgrade), portable ZIP execution, microphone permission and spoken
WER, the 30-minute soak, and the overlay/focus/DPI matrix on this build.

Evidence: `docs/qa/2026-12-06-rc7-youtube/`.
