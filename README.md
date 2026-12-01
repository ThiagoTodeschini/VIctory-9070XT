# This fork: Series S on an RX 9070 XT

This is droox's fork of
[avatarmanz/VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX),
with ports from other VIctory forks on top. Everything after the horizontal
rule below is the upstream README, unchanged.

It has been tested on one machine only: Intel i9-14900K, Radeon RX 9070 XT
16 GB, 32 GB RAM, Windows 11, with the title run in the Series S profile
(`--console series-s`, 1080p output). Nothing here has been checked on other
hardware.

This repository does not contain or distribute any game files; everyone needs
their own dump of the title.

## What it adds

Each switch below is off unless it is set.

- **Fewer draws a frame, through the title's own level-of-detail settings:**
  `VICTORY_LOD_SCALE` (distance drawn in detail), `VICTORY_SMALL_CULL` (how
  small on screen a thing may be before it is left out) and
  `VICTORY_VEHICLE_LOD_BIAS` (how soon vehicles take simpler models), in
  `crates/victory-loader/src/lod.rs`. With list calls written down
  (`VICTORY_THIN`) the frame is as long as the longest lists take to
  translate, and fewer draws make shorter lists. Three of the four patched
  sites come from ToLIManl's VIctory-Hydra; the fourth makes the value stay
  when the world is loaded.
- **Anisotropic filtering:** `VICTORY_ANISOTROPY` (2 to 16) makes the
  title's trilinear samplers anisotropic. The first run with it makes every
  pipeline again (about a minute at a few fps, once).
- **Native ray tracing:** `VICTORY_NATIVE_RT=1` lifts the title's RDNA2 BVH
  loops to DXIL SM 6.6 RayQuery and builds the acceleration structures with
  DXR 1.1. It is ported from maren-halv/VIctory-Fast (`2472db10`, GPL-3.0),
  with the indirect light fixes of its commit `da834fef`. With
  `VICTORY_NATIVE_RT` unset, shader translation is byte for byte the same as
  before: all 25,694 shaders were translated again with 0 differences. The
  port, its checks and its risks are written up in
  [PORT-RT-NATIVO.md](PORT-RT-NATIVO.md) (in Portuguese). The launcher runs
  it with the title's BVH builder on (`VICTORY_BVH_BUILDER=1`), the stand-in
  for indirect light at `VICTORY_AMBIENT=0.8` and the band
  `VICTORY_AMBIENT_RT=0.5,4`, the set that looked right both indoors and
  outdoors.
- **Smaller ports found in the history:** bounds for reflections and for the
  light of particles (`VICTORY_REFLECT_MOST`, `VICTORY_AMBIENT_ALPHA`) and
  CPU-side changes from ProjectLeonida/mandy; CPU-side pieces from
  VIctory-Fast; thread placement (`VICTORY_TITLE_AFFINITY`); memory fixes by
  kripotker and mavis140; new card memory resident without MakeResident
  unless `VICTORY_WAIT_RESIDENT=1` (from FrozenGuy7/VIctory-RAZDA-NV);
  Belobug's PR #477 (`VICTORY_WC_NO_BACK`); a tree culling fix; DualSense
  output (vibration and adaptive triggers); textures the title rewrites in
  place kept in step (TV and phone video); audio DSP convolutions (TVs, phone
  calls, reverb); stream replacement (`VICTORY_REPLACE_STREAMS`).
- **FidelityFX 2x frame generation:** `VICTORY_FRAMEGEN=1` (optional, off
  unless set) doubles the frames shown with AMD's FidelityFX frame
  generation. It needs the FidelityFX SDK's DirectX 12 DLLs, which are not
  part of this repository (see "Building and running").
- **A launcher:** `scripts\play-series-s.cmd`, with the settings this fork is
  played with, each group commented.

## Measured

At one spot of the map (a gas station, the same save, a 60 s window), on the
machine above, in real frames per second (not counting generated frames):

| Configuration | Real fps |
|---|---|
| No ray tracing (build before the light fixes) | 38.2 |
| Native ray tracing, before the `da834fef` light fixes | 29.2 to 31.2 |
| Native ray tracing, after them, with the launcher's keys | 33.8 to 37.2 |

Indoors, in one room, with the launcher's ray tracing keys: 32 to 35 real
fps, against 21 for the build before the light fixes (same room, same
machine).

Without ray tracing, the draw cut alone took the same spot from 34.0 to 36.4
fps, and 40.3 with `VICTORY_WINDOWS_BAR_MB=2048` (measured on 2026-11-30, see
the commit message of the level-of-detail change).

These are numbers from one place on one PC, not a benchmark. The runs were
made with launchers that also had the FidelityFX upscaler and frame
generation on, which `scripts\play-series-s.cmd` leaves off by default.

## Building and running

The toolchain is pinned in `rust-toolchain.toml`; the requirements are the
ones listed under "How to run it" in the upstream README below.

```powershell
cargo build --locked --release -p victory
copy victory.example.toml victory.toml   # set game_dir to your own dump, outside this folder
scripts\play-series-s.cmd                # no ray tracing
scripts\play-series-s.cmd RT             # native ray tracing
```

`SAFE` (or `FAST`) can be added to choose the mode; without it the launcher
uses SAFE without ray tracing and FAST with it, as tested. The log goes to
`logs\`. AMD's FidelityFX upscaler and 2x frame generation stay off unless
`VICTORY_FFX_DIR` names a folder with the FidelityFX SDK 2.x's DirectX 12
DLLs from `Kits\FidelityFX\signedbin` (`amd_fidelityfx_loader_dx12.dll`,
`amd_fidelityfx_upscaler_dx12.dll` and
`amd_fidelityfx_framegeneration_dx12.dll`), which are not part of this
repository.

## Not tested, and known risks

- A long session moving around the map with the current ray tracing build;
  the in-game runs were short, and the longest was 10 minutes standing still.
- Ray tracing together with `VICTORY_WINDOWS_BAR_MB`: with both on, the card
  hung after 4 minutes, and the cause was not isolated. The launcher leaves
  it out with ray tracing. Without ray tracing it was only measured in short
  runs.
- Minimizing and alt-tabbing with ray tracing on.
- Static ray tracing structures are no longer let go when unused (that is
  what fixed the dark indirect light), so their number grows during a
  session.
- Pre-mapped vertex and index pages are not given back; they are capped at
  3 GiB and 4,095 copies.
- The first run with ray tracing translates every shader again (minutes of a
  black or broken screen) and the shader cache grows by about 1 GB.
- VIctory-Fast's ray tracing keys (`VICTORY_BVH_BUILDER=0` with
  `VICTORY_AMBIENT=0`) blow the windows out white indoors in this fork; which
  of the two causes it was not isolated.

## Credits for this fork

The upstream credits are below. On top of them, as recorded in the history:

- **avatarmanz**: VIctory-7900XTX, the line this fork follows.
- **maren-halv/VIctory-Fast**: native ray tracing, its light fixes, CPU-side
  pieces and the thread placement idea.
- **ToLIManl's VIctory-Hydra**: the level-of-detail sites behind the draw cut.
- **ProjectLeonida/mandy**: reflection and particle light bounds, CPU-side
  changes.
- **kripotker** and **mavis140**: memory fixes.
- **Belobug**: PR #477 and earlier work credited upstream.
- **The Void (MasterDomino)**: the tree culling fix.
- **TG0000** and **TaynanGT**: thread placement.
- **FrozenGuy7/VIctory-RAZDA-NV**: card memory without MakeResident.
- **Ahmet Dedeler**: textures rewritten in place.
- **Yve**: audio DSP convolutions.
- **Project Neptune VI**: stream replacement.
- **PastiiJay** (commit `9e7082f`, through mintymerry7's rdna4-perf branch): FidelityFX 2x frame generation.
- This fork's changes were made with [Claude Code](https://claude.com/claude-code).

---

# VIctory on an RX 7900 XTX

A fork of [VIctory](https://github.com/Marvisak/VIctory), a compatibility layer
that runs an Xbox Series title natively on Windows from files the user supplies.

## The goal

**The Series X version at 4K output (drawn at 1440p) with ray tracing on,
looking the way it does on the Xbox**, on an AMD RX 7900 XTX first.

In this order:

1. **A correct picture.** Textures and models reach full detail and stay there
   (no pop-in or pop-out, no flickering trees), and ray-traced lighting is right:
   not too dark, not too bright, no flicker.
2. **Then the frame rate:** 30 fps or more with ray tracing on, then as high a
   frame rate and as low frame times as the PC allows.
3. **Then smaller PCs:** 32 GB (later 16 GB) of RAM and smaller cards.

The way there is **porting, not emulating**: patching the title's renderer so it
behaves the way a PC renderer does, rather than having the layer watch and copy
the console's shared memory every frame. Shaders are translated ahead of time
into a versioned store that is kept between builds. The Series S profile and
ray tracing off stay available.

**This repository contains no game files, code or assets.** You need your own
copy of the game. It is not affiliated with or endorsed by the game's developer
or publisher.

## Where it stands (2026-11-26)

Tested on one machine only: Windows 11, Intel i9-12900K, 64 GB RAM, Radeon
RX 7900 XTX, renderer patches 1, 2, 5, 6 and 7 on. Runs of 270 s in a city
street: standing still, then walking and turning the camera.

| Version | Standing | Walking | RAM |
|---|---|---|---|
| **Series X, 4K drawn at 1440p, ray tracing on (the goal)** | 99 ms (10 fps) | ~110 ms (9 fps) | 45 GB |
| Series X, 4K drawn at 1440p, ray tracing off | 49 ms (20 fps) | ~62 ms (16 fps) | 45 GB |
| Series X, 1080p output, ray tracing off | 40 ms (25 fps) | ~43 ms (23 fps) | 42 GB |
| Series S, ray tracing off | 43 ms (23 fps) | ~64 ms (16 fps) | 37 GB |

Fixed 2026-11-26: trees and palms dropping out for a few frames, and most of the
lighting swinging between too dark and too bright in lamp-lit rooms. Both came from
indirect draws whose arguments sit in renderer patch 1's in-place memory being
prepared before the title's culling had written them; they are now prepared one at
a time right before they run (`VICTORY_PORT_CONSTANTS_ORDER`, on by default, about
2-5 ms). Rooms lit only by bounced light are no longer black with ray tracing
(`VICTORY_AMBIENT_RT=0.7,1.5`, which `Play-Watched.ps1 -RayTracing` sets).

Still open: models and textures stay at their lowest detail for a long time while
the title streams (worst in the intro): the title paces its streaming by its own
frames, so it loads about three times slower at 10 fps than at 30; ray-traced
structures of moving objects are partly corrupt (the rays follow some 450 stray
pointers a frame).

Earlier measurements with ray tracing off:

| | |
|---|---|
| City street, Series S profile, renderer patches 1, 2, 5, 6 and 7 on | about 45 ms a frame (about 22 fps, 44.9 ms in run merge-5) |
| Same, patches 1, 2, 5 and 6 | 45.6 ms, p95 47 ms |
| Same, patches 1, 2 and 5 | 47.3 ms (about 21 fps), p95 49 ms |
| Series X profile, patches 1+2 | about 53 ms (about 19 fps) |
| Same scene before the patches | 57-75 ms (13-17 fps) |
| Shaders the title uses that translate | all of them (25,790 of 25,985; the rest are unused geometry shaders) |
| Memory | about 30 GB of private memory, 10.5 GB of VRAM: **64 GB of RAM recommended** for now |

It started at 280 ms a frame in the same scenes three days earlier. What sets
the frame now is the one thread that submits the title's work to the card
(about 40 ms); the card itself needs about 36 ms and now waits about 7 ms a frame with nothing queued.

### Renderer patches (off by default while they are tested)

| Switch | What it does |
|---|---|
| `VICTORY_PORT_CONSTANTS=1` | The title's 174 MB constants heap is read by the card where the title writes it: no uploads, no fills |
| `VICTORY_PORT_DESCRIPTORS=1` | The title's descriptor-table stores are patched (byte-checked) to report the slots they write, instead of a scan of ~600,000 slots a frame |
| `VICTORY_PORT_CBV=1` | Translated shaders read constant buffers in place as raw bytes (~22,000 fills a frame to none; -4.7 ms) |
| `VICTORY_PORT_GUARD=1` | The write guards' lock is shared by faults and refreshes, with a claim per 64 KiB block; the submission's planning runs beside it (title threads' waits 29 ms to ~2 ms a frame; -2 ms) |
| `VICTORY_PORT_JOURNAL=1` | The heaps' records are asked for at the title's submit, and the journal's notes are split into 64 parts with locks of their own (the submit thread's waits ~5 ms + 1 ms to ~0.3 ms; -1 to -3 ms) |

### Other switches

| Switch | What it does |
|---|---|
| `--console series-s` | The Series S profile: 1080p output, about 5 ms faster, a softer picture |
| `VICTORY_OUTPUT=1920x1080` | The title renders to that output size itself (Series X profile; about 16 ms less card time) |
| `VICTORY_FRAME_INTERVAL_MS=16.667` | Lets the title go above 30 fps (menus and videos reach 60; the game's clock stays right) |
| `VICTORY_AMBIENT_SETTLE` | How fast light settles after walking indoors (on by default, `250,3`; `0` turns it off) |
| `VICTORY_TEXTURE_STORE=1` | Converted textures kept between runs (about 8 ms a frame for now: off) |

What is known to be wrong:

- Trees, signs and far objects flicker in the distance in some places.
- Lighting is too bright or too dark after walking indoors, until the title has
  run for a while; rooms with little direct light are too dark without `-RayTracing`.
- Textures of what just came into view appear late while the title streams.
- The first run of a new build stutters while the driver makes pipelines
  (`victory warm` makes them ahead).
- Recording a frame in the world makes the title's own watchdog end it.

## How to run it

You need Windows 10/11 x64, a CPU with AVX2, a Direct3D 12 GPU with shader
model 6.6 and mesh shaders, Rust (the toolchain is pinned), the MSVC build
tools, and your own dump of the title.

```powershell
git clone https://github.com/avatarmanz/VIctory-7900XTX
cd VIctory-7900XTX
copy victory.example.toml victory.toml      # then set your paths, outside this folder
cargo build --locked --profile diag -p victory --features diagnostics
scripts\play.ps1 -Exe <path of your copy's executable>
```

`scripts\play.ps1 -Safe` leaves out the newest, faster ways; try it first when
something is wrong. `-RayTracing` turns the title's ray-traced indirect light on.

For PC FSR 4.1.2, set `[paths].fidelityfx_dir` in `victory.toml` or
`VICTORY_FIDELITYFX_DIR` to the folder containing AMD's signed
`amd_fidelityfx_upscaler_dx12.dll`. Use the DirectX 12 upscaler in
`Kits/FidelityFX/signedbin`. [AMD FSR SDK 2.4.0](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/v2.4.0/Kits/FidelityFX/signedbin)

`scripts\play.ps1 -Exe <path> -Fsr4K quality` selects 2560×1440 input for
the retail 1.0.2.1 Series X 4K SDR profile. `balanced` selects 2258×1270
and `performance` selects 1920×1080. All three output 3840×2160. With
`victory run` directly, set `VICTORY_FSR_4K` to the preset name.
The log reports the provider at context creation and the actual input and
output sizes at the first successful temporal dispatch. The title profile
and PC FidelityFX bridge were ported from [DexNom/VIctory](https://github.com/DexNom/VIctory/commit/ab34a8b21477c94da2a6cf07249138e8bc84602e).

On a hybrid-graphics PC, the runtime and offline pipeline checks prefer a
high-performance adapter with Shader Model 6.6. The runtime logs its adapter
name, PCI vendor and device IDs, and dedicated VRAM. Set
`VICTORY_D3D12_ADAPTER` to a zero-based DXGI index or part of the adapter's
name to select it explicitly. With the launcher, pass
`-More @{VICTORY_D3D12_ADAPTER='NVIDIA'}`.

Before the first run, ahead of time (both can be stopped and go on later):

```powershell
target\diag\victory.exe shaders <the shader archives>   # every shader translated, minutes
target\diag\victory.exe warm --used                     # pipelines earlier runs drew with, for a new driver or build
```

Commands, debugging switches and upstream's own description:
[docs/README-fxceless.md](docs/README-fxceless.md). Every `VICTORY_...` switch is
described in a comment where it is read.

## What is different here

In short; the reasons and the measurements are in [docs/findings.md](docs/findings.md).

- **List calls are written down, not carried out, on the title's threads**
  (`VICTORY_THIN`): eight threads of ours translate them.
- **Submissions are prepared by a thread of ours and joined**
  (`VICTORY_ASYNC_SUBMIT`, `VICTORY_JOIN_PARTS`), with what can be spread over
  threads spread: refreshes, compares (AVX2), descriptor records, landings.
- **What shaders wrote comes back beside the write guards**, by the dwords that
  changed, on a thread of its own (`VICTORY_RELAY`, `VICTORY_LAND`).
- **Buffer fills that need bytes still on the card are done on the card**
  (`VICTORY_CARD_STEPS`) instead of waiting for it.
- **The title's writes are caught more cheaply**: one view opened at a fault,
  blocks that rest, places in the title's code that look before they write.
- **Textures go up on a copy queue of their own** and a slot shows one only after
  its upload ran, which also ended a device loss that came every 15 minutes or so.
- **Boats float**: textures that shaders write and the title's CPU reads go back
  to title memory (from fxceless and Geckomacabre, on by default here).
- **Frame record and replay** with per-pass times and shader variants compared
  turn by turn ([docs/replay.md](docs/replay.md)).

## Credits

This is a tree of other people's work with more on top. The history is kept, and
commits taken from elsewhere name the commit and its author.

- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors: the loader, the runtime services, the Direct3D 12 back end and
  the shader recompiler.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**: the fork
  this one started from, and the people whose pull requests it carries.
- **[DexNom/VIctory](https://github.com/DexNom/VIctory)**: ray tracing fixes,
  cube gradients, sparse textures.
- **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**:
  the ambient light idea, pipeline workers, and work by romainhedouin.
- **[FQY55kai/ZJOU-VICTORY](https://github.com/FQY55kai/ZJOU-VICTORY)**.
- **[myokex/victory-amd](https://github.com/myokex/victory-amd)**: the guard over
  every view of a page (with Spexivus, joroyt and tightfall), and Joshua Odom's
  reads into title memory.
- **Geckomacabre** and **cxy0072019-sketch**: the texture read-back.
- **[XCL](https://github.com/ivall/xcl)** (GPL-2.0-only) was read for how the same
  title behaves under another layer; no code of it is here.
- This fork's changes were made with [Claude Code](https://claude.com/claude-code).

## License

GPL-3.0-or-later, as VIctory. See [LICENSE](LICENSE); the one file that is not
covered is named in [docs/asset-policy.md](docs/asset-policy.md).
