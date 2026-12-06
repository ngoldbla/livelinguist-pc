# v1.0.0-rc.7 validation with YouTube system audio (2026-12-06)

Real end-to-end check of the published `v1.0.0-rc.7` Windows build on the owner
PC, with audio played from YouTube in Microsoft Edge and captured through WASAPI
loopback. This is a validation record, not a new release.

## Confirmation

**Confirmed: the `v1.0.0-rc.7` Windows build works on Windows 11 x64.** The
published installer matched its published SHA-256, installed over the previous
build, registered as `1.0.0-rc.7`, passed `--self-test`, and completed a real
YouTube session (system audio -> live captions -> click-to-simplify) including
overlay, expanded transcript, summary, and export. Three content-free latency
runs report `valid: true`. See *What was exercised* and *Results* for the exact
scope and the items not claimed by this run.

## Build and install

| Field | Value |
|---|---|
| Release | `v1.0.0-rc.7` (pre-release) |
| Installer | `LiveLinguist-1.0.0-rc.7-setup.exe`, 57,695,009 bytes |
| SHA-256 | `f04b87c8b26fff3a59b83c74e71af12735554c3688e7ebbbb3cd09039617d05f` (matches `SHA256SUMS.txt`) |
| Install | silent per-user install, exit 0, no elevation |
| Installed apps entry | `Live Linguist 1.0.0-rc.7` |
| Installed `livelinguist.exe` SHA-256 | `0e305a3c868adf97b361196a3ba85e7a61803c322618dca8f1c3acdcb64c8592` |
| Self-test | `{"ok":true,"packaged":true,"gpuix":"ok","core":"ok"}`, exit 0 |
| Models | reused from `%LOCALAPPDATA%\LiveLinguist\models` (Nemotron ASR + Qwen3 GGUF), no new download |

Host: Windows 11 Pro 10.0.26300, Ryzen 9 3900X (12 cores), 127.9 GB RAM,
RTX 5060 Ti, one 2560x1080 display, default output **LG HDR WFHD (NVIDIA High
Definition Audio)**. Inference is CPU-only, as specified for 1.0.

## What was exercised

1. YouTube in Edge, **system audio** selected in the app, live captions.
2. Click-to-simplify on finalized sentences (same language, no translation).
3. Caption overlay over the YouTube window; expanded transcript; console.
4. Pause/stop, session summary, plain-text export.
5. Content-free latency benchmark against the same public-domain NASA clip
   downloaded from YouTube, plus the German fixture.

### YouTube sources (both public domain)

| Use | Video | Rights |
|---|---|---|
| Live screenshots | VOA Learning English, *Everyday Grammar: For & Since*, <https://www.youtube.com/watch?v=q3B-t5Ikrz8> | U.S. Government work, public domain |
| 60 s benchmark video | NASA Johnson, *Expedition 41 Crew Profile: Elena Serova*, <https://www.youtube.com/watch?v=D1aFkm_xDoE> | NASA, public domain |

The VOA run is actual playback in Edge; the app captured the default endpoint
through WASAPI loopback. The 60 s MP4 was produced by the caption-latency
harness in the private `livelinguist-testing` repo from the YouTube audio/video
of the NASA clip (all timestamps aligned), because the harness needs a media
clock and SRT to report latency.

## Results

### Live YouTube session

- Captions flowed from YouTube system audio; 12 sentences in a 1 min 35 s
  session; the summary screen and export worked.
- Five finalized sentences were clicked in the timed window; all five showed a
  simplified version (5/5), each within ~2 s of the click.
- Good simplifications observed, for example:
  - *Talks about a period or duration of time* -> "Talk about a time period.
    It can be years, months or days."
  - *doesn't have to be an exact number, but it needs to refer to a period of
    time* -> "You can use any number. But it must refer to a period of time,
    not an exact count."
  - *Wait, let me try we're going to New York for the weekend.* -> "We are
    going to New York for the weekend."
- The validator sometimes marks a rewrite "~ simplified - may not be exact".
  That is expected behaviour, not a silent failure: a few rewrites drifted
  (an example is kept in the NASA video). Quality remains the known 0.6B-model
  limitation recorded in the ASR improvement notes.

Screenshots (full desktop, so the YouTube source is visible):

| File | State |
|---|---|
| `01-live-captions-simplified.png` | console + YouTube, live partial, three simplified sentences |
| `02-caption-overlay.png` | caption overlay over the YouTube window |
| `03-expanded-transcript.png` | expanded transcript |
| `04-session-summary.png` | session summary (duration, sentences, export) |

### Content-free latency runs

Harness: `livelinguist-testing/runners/pc-latency/benchmark.ts`, installed
`livelinguist.exe`, shipping defaults (no `LL_ASR_*` overrides).

| Run | Partial p50 / p95 | Partial cov. | Final p50 / p95 | Final cov. | Clicks |
|---|---:|---:|---:|---:|---:|
| NASA clip from YouTube, 60 s | 1641 / 5661 ms | 83.3% | 6354 / 13714 ms | 58.3% | 3/3 simplified, p95 2733 ms |
| German Terra X fixture, 60 s | 2120 / 6253 ms | 88.9% | 5924 / 11354 ms | 83.3% | 6/6 clicked, 4 simplified, p95 2745 ms |
| NASA clip, Wikimedia copy, 60 s | 1640 / 6832 ms | 100% | 5378 / 13729 ms | 66.7% | 4/4 clicked, 3 simplified, p95 3034 ms |

All three runs report `"valid": true`; full content-free JSON is stored beside
this file (`benchmark-*.json`). The 60 s video is `rc7-youtube-60s.mp4`
(976x668, 20 fps, H.264 + AAC 48 kHz; audio is the YouTube track of the NASA
clip).

## Findings

- **A muted or 0% Windows output endpoint produces no captions.** The host was
  muted with volume 0 when testing began; loopback delivered silence and the
  live screen stayed on "Waiting for speech". Unmuting the default output fixed
  it immediately. Worth a support note: the app captures what Windows renders,
  so the endpoint must not be muted.
- The app used the correct default endpoint (LG HDR WFHD) without any device
  choice, and the Device menu named it explicitly.
- Overlay, expanded transcript, summary and plain-text export all worked in the
  same session; the exported file was opened and then deleted.
- No translation: originals and simplifications are both English (or both
  German).

## Privacy

All audio was processed on this PC. The screenshots and MP4 contain only the
public-domain YouTube captions and audio of the two clips above; no microphone,
meeting, or local transcript is included. The harness writes only content-free
JSON. The one exported transcript used to verify export was deleted after the
check.

## Reproduce

```powershell
# Install
Start-Process .\LiveLinguist-1.0.0-rc.7-setup.exe -ArgumentList '/S' -Wait
& "$env:LOCALAPPDATA\Programs\LiveLinguist\livelinguist.exe" --self-test

# Live: play https://www.youtube.com/watch?v=q3B-t5Ikrz8 in Edge, then
# SOUND -> System audio -> Start captions, click finalized sentences.

# Content-free benchmark (from the livelinguist-testing checkout)
bun runners\pc-latency\benchmark.ts `
  --app "$env:LOCALAPPDATA\Programs\LiveLinguist\livelinguist.exe" `
  --fixture runners\pc-latency\fixtures\youtube-elena-serova.json `
  --mode live --seconds 60 --click-every-n 2 `
  --record target\autoresearch\rc7-youtube\rc7-youtube-60s.mp4 `
  --ffmpeg C:\path\to\ffmpeg.exe
```
