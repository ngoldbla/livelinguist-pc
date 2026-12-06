# README media

| File | What it is |
|---|---|
| `german-60s.mp4` | Real 60 s German run on Windows with `v1.0.0-rc.4`: system audio, live ASR, every second finalized sentence clicked for a simplification. 1196×828, 20 fps, H.264 + AAC 48 kHz stereo. |
| `readme-german.gif` | 30 s preview of the MP4 (00:13–00:43), 960 px wide, 12 fps. |

Both contain only the public fixture clip's captions and audio. The clip is
*Wie Fasten den Stoffwechsel verändert* (3sat/nano, Terra X), CC BY 4.0, from
[Wikimedia Commons](https://commons.wikimedia.org/wiki/File:Wie_Fasten_den_Stoffwechsel_ver%C3%A4ndert_(CC_BY_4.0).webm).
No microphone input, system audio, or local transcript is included.

Regenerate with the T42 harness, which now lives in the private
[`ngoldbla/livelinguist-testing`](https://github.com/ngoldbla/livelinguist-testing)
repo (`runners/pc-latency/`). Run from a checkout of that repo:

```powershell
bun runners\pc-latency\benchmark.ts `
  --fixture runners\pc-latency\fixtures\german-fastening.json `
  --source-ui --mode live --seconds 60 --start-seconds 3 `
  --click-every-n 2 `
  --record target\autoresearch\readme-60s\german-60s.mp4 `
  --out target\autoresearch\readme-60s
```

Method and measured numbers: `docs/qa/2026-11-25-german-live-baseline.md`.

## Validation media

`docs/qa/2026-12-06-rc7-youtube/` holds the `v1.0.0-rc.7` YouTube validation:
live console/overlay/expanded/summary screenshots and `rc7-youtube-60s.mp4`
(public-domain NASA clip played from YouTube, 60 s, aligned audio). It also
records the finding that a muted or 0% Windows output endpoint gives WASAPI
loopback silence and therefore no captions.

