# Ideas from Minecraft: Java Edition's optimization mods

Sunset takes **ideas only** from the Java optimization mods: no code was read or copied from any of them. Each
idea below was checked against Horizon's own source (Nightly 2026-11-03, `2944480`) to see whether Horizon
already does it. Then the profile of a real laptop decided what Sunset should do first.

The mods are Modrinth's most-downloaded `optimization` mods (November 2026).

## Rendering

| Mod | The idea | In Horizon already | Sunset |
|---|---|---|---|
| **Sodium** | Compact chunk vertices (fewer bytes per vertex) | Yes: 24-byte vertices, whole faces packed to one 24-byte record per quad (`mesher.rs`, `mesher/packed.rs`) | n/a |
| Sodium | Many chunk sections in one draw call, shared buffers | Yes: one arena, `multi_draw_indexed_indirect` per page (`gfx/arena.rs`) | n/a |
| Sodium | Skip section faces pointing away from the camera | Yes: 7 facing buckets per section (`mesher/sides.rs`) | n/a |
| Sodium | Cave culling: walk the sections the camera can see into | Yes: vanilla's occlusion graph on a worker, plus GPU occlusion queries (`gfx/occlusion.rs`, `gfx/cull.rs`) | n/a |
| Sodium | Animate only the textures on screen | Yes (`gfx/animate.rs`) | n/a |
| Sodium | Chunk-build budget: don't let meshing work starve the frame | Partly: a priority queue and an upload time budget, but **every core meshes and generates at once** | **Worker governor** (the main feature) |
| Sodium | Fog culling: skip sections hidden by fog (underwater, lava, blindness) | No | Later: there's no clean hook for it yet |
| **Entity Culling** | Don't draw entities and block entities hidden behind walls | Yes, **off by default** (`entityCulling`); it builds an entity's geometry before deciding | Not in the preset: no gain measured in the benchmark scenes |
| **More Culling** | Leaf culling: skip leaf faces nobody can see | Yes, **off by default** (`leafCulling`); `hollow` stops at section borders | Opt-in **leaf culling across sections**: visibly thinner canopies, no measured gain |
| **Enhanced Block Entities** | Draw static chests, signs, beds and banners as cached geometry, not per frame | Yes, **6 of 7 caches off by default** (`blockEntityCache*`) | Opt-in **block-entity caches** |
| Greedy meshing (Minecraft clones, voxel engines) | Merge coplanar faces that look the same into larger quads | No | Tried in 0.2-0.3.0 (forest GPU 7.9 → 4.2 ms on Nightly 11-03), **removed in 0.3.1**: Horizon's own compact quads save the same on `main` |
| **ImmediatelyFast** | Batch the HUD and text instead of drawing piece by piece | Mostly: one HUD batch per frame, rebuilt every frame | n/a: the HUD costs about 0.03 ms of GPU here |
| **Particle Core** | Frustum-cull particles | Not in this Nightly (newer Nightlies add `particleCulling`) | Later |
| **Sodium Extra** | Switches for fog, sky, animations, particles | Yes (`horizon-graphics.txt`) | n/a |
| **Distant Horizons** | Low-detail far terrain | Yes (`lodDistance`) | n/a |

## Frame pacing and power

| Mod | The idea | In Horizon already | Sunset |
|---|---|---|---|
| **Dynamic FPS** | Lower the frame rate when the window is in the background or minimised | Partly: vanilla's AFK and minimised throttle, Battery Mode. **A visible window you aren't using still draws at full speed** | **Background FPS**: 30 FPS unfocused, 5 FPS minimised |
| Thread priorities (Linux `nice`, as Horizon does there) | Helper threads run behind the render thread | On Linux and macOS. **On Windows, `behind_server` does nothing** | **Windows helper priority**: helpers at below-normal |

## Game logic, memory and networking

| Mod | The idea | Why Sunset leaves it for later |
|---|---|---|
| **Lithium** | Cheaper collisions, AI, hoppers, block lookups | The profiled laptop spends 1-2 ms of CPU per frame and 6-9 ms waiting on the GPU, so faster game logic wouldn't raise FPS there |
| **FerriteCore**, **ModernFix**, Memory Leak Fix | Less memory, faster start | Horizon's memory is already about half of vanilla's (its own benchmark) |
| **C2ME** | Generate chunks on many cores | Horizon already does: the problem on a laptop is the opposite one |
| **ScalableLux**, Starlight | Faster light engine | Light runs on the workers, so the governor already paces it |
| **Krypton** | Leaner network stack | Not a bottleneck in single player |
| **ServerCore** | Back off work when the server is behind | The same idea as the governor, on the client |
| **FastQuit**, Remove Reloading Screen | Hide waits | Not about frame rate |

## OptiFine's performance options

| Option | In Horizon | Verdict |
|---|---|---|
| Lazy Chunk Loading, Smooth World | Chunk loading on a worker pool; single player on its own server thread | Already there |
| Chunk Updates per frame | `chunkUpdates`, `uploadBudgetKiB` | Already there |
| Dynamic Updates (load faster standing still) | No | Not worth it: CPU and upload work, and the profiled laptop waits on the GPU |
| Fast Math (smaller sine table) | Vanilla's full 65,536-entry table (`horizon_core::geometry::trig`) | Would break vanilla parity: the same table drives world generation, mob AI and movement |
| Smart Animations | Only visible textures animate (`gfx/animate.rs`) | Already there |
| Render Regions | One arena, `multi_draw_indexed_indirect`, GPU culling | Already there |
| Fast Render | No OpenGL state machine to trim | Not applicable |
| Smooth FPS | Frame latency fixed at 2 | Obsolete: lower latency costs FPS on a GPU-bound laptop |
| Fog, sky, clouds, weather, particles, entity distance, shadows | Vanilla and Horizon options | Already there |
| Dynamic Lights | Extras, off by default, per vertex with no remeshing | Already there, and cheaper than OptiFine's |
| Lagometer | Performance overlay, F3 charts, GPU pass timers | Already there |

## Greedy meshing and Horizon's compact quads

Sunset 0.2 added greedy meshing (merging block faces that draw the same pixels). On Nightly 11-03 it took forest GPU
time from 7.9 to 4.2 ms per frame. The next day Horizon itself gained a compact quad layout (`mesher/packed.rs`:
one 24-byte record per whole block face instead of four vertices), which saves the same GPU time. The two can't run
together without changing Horizon's terrain shader: a merged face's UVs count blocks, past what the layout's
records hold. On Horizon `main` they measured the same, so Sunset 0.3.0 left greedy meshing off by default and
0.3.1 removes it.

## What the profile said

On a Core Ultra 7 155U with Intel Graphics (15 W, 2000x1125 window), Horizon's own `--benchmark standard`
showed the frame almost entirely on the GPU (CPU 1-2 ms, GPU 6-9 ms). Its slow-frame log showed frames of
70-300 ms whose spans were waiting, not working.

Halving the chunk workers (`HORIZON_WORKER_THREADS`) doubled the 1% lows and tripled the 0.1% lows. Lowering
their priority alone helped far less. That points to a shared budget, not CPU scheduling: on a U-series laptop,
CPU cores and the integrated GPU share one power limit and one memory bus, and 13 cores meshing chunks take
both from the GPU. That's why the worker governor is Sunset's first feature. [benchmarks.md](benchmarks.md)
has the numbers.
