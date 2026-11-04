# Benchmarks

Every number here comes from Horizon's own benchmark (`horizon-client --benchmark standard`). It creates the
world `horizon-benchmark` (seed 1234), flies four 12-second scenes (village, forest, ocean, mountain) with VSync
off and the frame rate unlimited, and writes a report. Frame figures are Horizon's: average FPS, the 1% and 0.1%
lows (the average frame time of the slowest 1% or 0.1% of frames, as FPS), the slowest frame, and the frames the
game's own slow-frame log (`HORIZON_SPIKES=20`) recorded at 50 ms or more.

## The machine

| | |
|---|---|
| Laptop | Intel Core Ultra 7 155U (2 P-cores, 8 E-cores, 2 LP E-cores, 14 threads, 15 W), 32 GB |
| GPU | Intel Graphics (integrated), driver 101.8801, Vulkan |
| OS | Windows 11 (26200), on AC power |
| Window | 1600x900 at 125% scaling: the game draws 2000x1125 |
| Settings | the player's own: render distance 12, Fancy, everything else default |
| Horizon | Nightly 2026-11-03 (`2944480`). Stock is the Nightly's own release build; Sunset is the launcher's native build of the same commit (`performance` profile) |

## Sunset against stock

Three rounds, each running stock, then Sunset with its governor and preset off, then Sunset. Every run started
after a 2-minute cool-down. A 15 W laptop gets slower as it heats up, so running variants back to back (or one
after another, cold then hot) measures the heat, not the game. Figures are the mean ± standard deviation over the
rounds.

### All four scenes

| | Avg FPS | 1% low | 0.1% low | Frames ≥ 50 ms per run |
|---|---|---|---|---|
| Stock Horizon | 156 ± 25 | 64 ± 10 | 35 ± 4 | 2.7 |
| Sunset, governor off | 167 ± 28 | 109 ± 16 | 88 ± 26 | 1.0 |
| **Sunset (defaults)** | **174 ± 30** | **115 ± 20** | **94 ± 29** | **0** |
| Sunset against stock | **+11%** | **+79%** | **+170%** | |

### Per scene

| Scene | | Avg FPS | 1% low | 0.1% low | Slowest frame |
|---|---|---|---|---|---|
| Village | Stock | 182 | 62 | 32 | 32 ms |
| | Sunset | 203 | 136 | 125 | 8 ms |
| Forest | Stock | 137 | 55 | 33 | 33 ms |
| | Sunset | 154 | 108 | 96 | 11 ms |
| Ocean | Stock | 163 | 78 | 37 | 38 ms |
| | Sunset | 172 | 104 | 58 | 35 ms |
| Mountain | Stock | 143 | 63 | 36 | 29 ms |
| | Sunset | 168 | 111 | 97 | 11 ms |

"Sunset, governor off" still has the Windows helper priority. That one change gives most of the gain in the lows.
The governor adds the rest: a few percent of average FPS, and no frames of 50 ms or more in any run.

The `performance` build profile Sunset is built with is, by Horizon's own measurements, slightly *slower* than the
Nightly's `release` build (about 0.1 ms more CPU per frame). The difference works against Sunset here.

## How the hotspot was found

The first profile of stock Horizon had a median CPU time per frame of 1.0-1.9 ms, against 6-9 ms of GPU time:
the game waits on the integrated GPU. Its slow-frame log showed frames of 70-300 ms whose slowest spans were
`encode` (`CommandEncoder::finish`) and `submit` (`Queue::submit`). Both are cheap CPU calls, yet they took
hundreds of milliseconds of wall time with only 1-2 ms of CPU. The thread wasn't working: it was waiting.

One run per change, from the stock Nightly (sequential, so heat adds noise of about ±10%):

| Change | Avg FPS | 1% low | 0.1% low | Frames ≥ 50 ms |
|---|---|---|---|---|
| Stock (two runs) | 105-152 | 46-61 | 15-39 | 6-8 |
| 9 workers instead of 13 (`HORIZON_WORKER_THREADS=10`) | 117-186 | 77-109 | 53-66 | 4 |
| 6 workers (`HORIZON_WORKER_THREADS=7`, two runs) | 116-199 | 81-134 | 37-119 | 0-1 |
| Every normal-priority thread of the game lowered from outside | 116-180 | 63-86 | 32-41 | 4 |
| Render resolution 50% | 119-187 | 49-77 | 26-34 | 2 |

- Fewer workers fixed the stutters, so the workers cause them.
- Halving the resolution barely moved the forest (GPU 8.4 → 7.9 ms): the GPU is limited by geometry there, not
  pixels.
- Lowering *every* normal thread from outside did little. That includes the graphics driver's own threads, which
  Horizon's queue submissions wait on. Sunset lowers only Horizon's helper threads, as they start. In the A/B above,
  that alone took the 0.1% low from 35 to 88.

The explanation consistent with all of this: on Windows, Horizon's 13 chunk workers run at normal priority, the
same as the Intel driver's user-mode threads. When they all mesh and generate at once, the driver's threads wait
for a core, and the render thread waits for the driver in `submit`. On a 15 W chip they also take power and
memory bandwidth from the GPU, which is what the governor addresses.

## The culling preset

Three interleaved rounds of Sunset with and without the preset (solid leaf culling, block-entity caches):

| | Avg FPS | 1% low | 0.1% low | Frames ≥ 50 ms per run |
|---|---|---|---|---|
| Preset off | 142.9 ± 23 | 83.2 ± 17 | 65.1 ± 26 | 1.0 |
| Preset on | 143.0 ± 25 | 83.8 ± 18 | 66.6 ± 25 | 0.7 |

No measurable difference in these scenes, and solid leaf culling changes how leaves look up close. The preset is
off by default and stays as an option (`/sunset culling on`). (This batch ran while the laptop was also in use,
so its absolute numbers are lower than the A/B above. Only the comparison inside the batch counts.)

## Not measured

- Chunk loading time. The benchmark's per-scene load times varied from 2 to 31 seconds between identical stock
  runs, too noisy to compare. The governor holds workers back only while you play. Menus, pause and loading
  screens get every worker.
- Other machines. A desktop with a dedicated GPU and a CPU that doesn't share its power with the GPU should gain
  less from the governor. Try it with `/sunset governor off` and on.
- Background FPS. It saves power, not frames: an unfocused window at 30 FPS instead of 120+.

## Run it yourself

```powershell
horizon-client.exe --resources <version>\.local\horizon-client\26.3 --game-dir <scratch> --home <scratch> `
    --width 1600 --height 900 --benchmark standard
```

Use a scratch game folder, so your worlds and options stay as they are. Let the computer cool down between runs,
and compare reports with the same window size and settings.
