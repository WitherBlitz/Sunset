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
| Horizon | Nightly 2026-11-03 (`2944480`) and `main` at `f40d4df` (2026-11-04, with the compact quad layout). Stock is the Nightly's own release build; `main` was built with the `fast` profile; Sunset is the launcher's native build (`performance` profile) |

## Sunset 0.3 (the final comparison)

Five builds, two rounds on a quiet machine (nothing else above 1.3% CPU, the GPU idle), a 50-second cool-down before
every run, the second round in reverse order. Mean ± standard deviation over the rounds, all four scenes.

| | Avg FPS | 1% low | 0.1% low | Frames ≥ 50 ms per run |
|---|---|---|---|---|
| S. Stock Nightly 11-03 | 170 ± 27 | 59 ± 23 | 34 ± 12 | 2.5 |
| A. Sunset 0.2 on Nightly 11-03 (greedy meshing on) | 192 ± 15 | 129 ± 7 | 114 ± 6 | 0 |
| B. Horizon `main` (compact quads), no mod | 239 ± 20 | 85 ± 18 | 40 ± 11 | 0.5 |
| C. Sunset 0.3 on `main`, greedy meshing on | 227 ± 23 | 134 ± 24 | 103 ± 42 | 0.5 |
| **D. Sunset 0.3 on `main`, defaults** | **229 ± 22** | **142 ± 13** | **109 ± 29** | **0** |

- Horizon's compact quad layout (one 24-byte record per whole block face, `mesher/packed.rs`) is what raises the
  average on `main`: terrain GPU time 3.4-4.4 ms per frame, against 4.7-6.6 ms on Nightly 11-03.
- On `main`, greedy meshing (C) draws with the same GPU time as without it (D): the compact layout already removed
  that cost, and greedy mode turns the layout off, because a merged quad's UVs need a different fixed-point step than
  the layout's records hold. 0.3.0 left it off by default; 0.3.1 removes it. D is what 0.3.1 runs.
- Sunset's thread work (D against B): 1% lows +67%, 0.1% lows +173%, no frames of 50 ms or more.
- Against the stock Nightly (D against S): average +35%, 1% lows +139%, 0.1% lows +225%.

### Greedy meshing on Nightly 11-03 (removed in 0.3.1)

Before the compact layout, greedy meshing was a large win. Two interleaved rounds, 2-minute cool-downs:

| | Avg FPS | 1% low | 0.1% low | Forest GPU per frame |
|---|---|---|---|---|
| Stock | 146 | 60 | 32 | 7.9 ms |
| Sunset 0.1 | 160 | 98 | 78 | 7.9 ms |
| Sunset 0.2 with greedy meshing | 209 | 141 | 125 | 4.2 ms |

Across the plains at spawn it merged 7% of block faces. Grass, dirt, sand and stone pick a random rotation per
block, and merging two blocks with different rotations would change how they look, so they stay apart. In forests
it merged far more: leaves have no random rotation and canopies are lit evenly. A pixel-by-pixel comparison of the
same views with greedy meshing on and off differed by more than 32/255 on 0.007-0.04% of pixels, all on animated
water (its texture had moved on a frame).

### Leaf culling across sections

Horizon's `hollow` mode, extended across section borders: 206 FPS on average against 209 without it (greedy meshing
on in both), and tree canopies look visibly thinner. Off by default.

## Where the time goes

### CPU, by thread

Each game thread's CPU time (Windows' own accounting, sampled every 2 seconds by its thread name) over the flights,
averaged over the two rounds:

| | Stock Nightly 11-03 | `main` + Sunset 0.3 |
|---|---|---|
| Chunk workers (generate, light, mesh) | 1.71 cores (72%) | 1.46 cores (63%) |
| Render thread | 0.31 cores (13%) | 0.45 cores (20%) |
| Server thread (single player) | 0.20 cores (8%) | 0.22 cores (9%) |
| Graphics driver, OS | 0.05 cores | 0.07 cores |
| Everything else (region writer, occlusion, chunk decoder...) | 0.06 cores | 0.07 cores |

The render thread uses more with Sunset because it draws about 35% more frames.

### GPU, by render pass

Horizon's own pass timers (`gpu_pass.*` in the benchmark report), ms per frame, mean of the two rounds:

| Scene | | Terrain, pass 1 | Terrain revealed by occlusion test, water | Screen effects | Hand, HUD, animated textures |
|---|---|---|---|---|---|
| Village | Stock | 3.81 | 0.92 | 0.24 | 0.03 |
| | Sunset 0.3 | 2.36 | 0.91 | 0.25 | 0.12 |
| Forest | Stock | 5.79 | 0.92 | 0.10 | 0.04 |
| | Sunset 0.3 | 3.47 | 0.97 | 0 | 0.12 |
| Ocean | Stock | 2.87 | 1.96 | 0 | 0.05 |
| | Sunset 0.3 | 2.10 | 1.97 | 0 | 0.15 |
| Mountain | Stock | 5.27 | 0.74 | 0 | 0.04 |
| | Sunset 0.3 | 3.07 | 0.74 | 0 | 0.14 |

### Render thread, one frame

The forest scene on `main` + Sunset 0.3 with every frame's timed spans logged (`HORIZON_SPIKES=0`, 11,429 frames):
1.02 ms building the frame (`renderer`), 0.12 ms encoding GPU commands (`encode`), 0.39 ms of other work, then 1.96 ms
waiting for the GPU to free the next swapchain image (`r_acquire`). The CPU is nowhere near the limit.

## Sunset 0.1 against stock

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
