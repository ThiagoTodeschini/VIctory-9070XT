@echo off
setlocal
rem Plays the title as an Xbox Series S (1080p output) with the settings this fork is tested with.
rem Tested on one PC only: Intel i9-14900K (hybrid P/E cores), Radeon RX 9070 XT 16 GB, 32 GB RAM, Windows 11.
rem
rem Usage:  scripts\play-series-s.cmd [RT] [SAFE|FAST]
rem   (none)  no ray tracing, SAFE mode
rem   RT      native ray tracing (DXR 1.1 RayQuery, VICTORY_NATIVE_RT), FAST mode
rem   SAFE    leaves out the newer, faster ways (the first thing to try when something is wrong)
rem   FAST    list calls written down and translated by our own threads (VICTORY_THIN)
rem
rem Before the first run:
rem   1. Build:   cargo build --locked --release -p victory  (gives target\release\victory.exe)
rem   2. Copy victory.example.toml to victory.toml and set game_dir to YOUR own dump.
rem Each of these may be set beforehand to override the default:
rem   EXE             the VIctory executable    (default: ..\target\release\victory.exe)
rem   VICTORY_CONFIG  the config file           (default: ..\victory.toml)
rem   GAME_EXE        the title's executable    (default: game_scarlett_master.exe in VICTORY_GAME_DIR,
rem                                              else in game_dir of the config file)
rem   LOGS            where the log is written  (default: ..\logs)

for %%p in ("%~dp0..") do set "ROOT=%%~fp"
if not defined EXE set "EXE=%ROOT%\target\release\victory.exe"
if not defined VICTORY_CONFIG set "VICTORY_CONFIG=%ROOT%\victory.toml"
if not defined LOGS set "LOGS=%ROOT%\logs"

rem --- Arguments ---
set "RT=0"
set "MODE="
set "BAD="
for %%a in (%*) do (
  if /i "%%~a"=="RT" (set "RT=1") else if /i "%%~a"=="SAFE" (set "MODE=safe") else if /i "%%~a"=="FAST" (set "MODE=fast") else (set "BAD=%%~a")
)
if defined BAD (
  echo Unknown argument: %BAD%
  echo Usage: scripts\play-series-s.cmd [RT] [SAFE^|FAST]
  exit /b 2
)
rem Defaults as tested: SAFE without ray tracing, FAST with it.
if not defined MODE if "%RT%"=="1" (set "MODE=fast") else (set "MODE=safe")

rem --- Files ---
if not exist "%EXE%" (
  echo No "%EXE%". Build it first: cargo build --locked --release -p victory
  exit /b 1
)
if not exist "%VICTORY_CONFIG%" (
  echo No "%VICTORY_CONFIG%". Copy victory.example.toml to victory.toml and point it at your own dump.
  exit /b 1
)
rem game_dir is read from the config file when it is written as in victory.example.toml (single quotes).
if not defined GAME_EXE if defined VICTORY_GAME_DIR set "GAME_EXE=%VICTORY_GAME_DIR%\game_scarlett_master.exe"
if not defined GAME_EXE (
  for /f "tokens=1,* delims==" %%a in ('findstr /b /r /c:"game_dir *=" "%VICTORY_CONFIG%"') do (
    for /f "tokens=2 delims='" %%d in ("%%b") do set "GAME_EXE=%%d\game_scarlett_master.exe"
  )
)
if not defined GAME_EXE (
  echo Where is your dump? Set game_dir in "%VICTORY_CONFIG%", or VICTORY_GAME_DIR, or GAME_EXE.
  exit /b 1
)
if not exist "%GAME_EXE%" (
  echo No "%GAME_EXE%".
  exit /b 1
)
if not exist "%LOGS%" mkdir "%LOGS%"
rem victory.toml is looked for in the repository's root.
cd /d "%ROOT%"

rem --- Base set (the same as scripts\play.ps1) ---
set "VICTORY_TEXTURE_NO_WAIT=1"
set "VICTORY_RELAY=2"
set "VICTORY_WIDE_BACK=1"
set "VICTORY_CARD_REHASH_RUNS=1"
set "VICTORY_JOIN_COPIES=1"
set "VICTORY_INDIRECT_WINDOW=1"
set "VICTORY_RELAY_COPY=1"
set "VICTORY_CARD_STEPS=2"
set "VICTORY_INDIRECT_BATCH=2"
set "VICTORY_MAP_THREADS=1"
set "VICTORY_TITLE_PRIORITIES=0"
set "VICTORY_CARD_AWAKE=1"
set "VICTORY_SHOW_AFTER=1"

rem The title's thread affinity requests are remembered but not applied (chosen on a hybrid i9-14900K).
set "VICTORY_TITLE_AFFINITY=ignore"

rem Renderer patches 1, 2, 5, 6 and 7 (README.md, "Renderer patches"). PORT_CBV and SIZE_OWN_HANDLE change
rem how shaders are translated: the first run with them translates again.
set "VICTORY_PORT_CONSTANTS=1"
set "VICTORY_PORT_DESCRIPTORS=1"
set "VICTORY_PORT_CBV=1"
set "VICTORY_PORT_GUARD=1"
set "VICTORY_PORT_JOURNAL=1"
rem Patch 1's one-at-a-time indirect draws (the tree fix) off: on the RX 9070 XT it took heavy scenes
rem from about 18 to 9-11 fps.
set "VICTORY_PORT_CONSTANTS_ORDER=0"
rem AMD's compiler makes the compute pipelines it crashed on (RX 9070 XT, driver 32.0.32029.2010).
set "VICTORY_SIZE_OWN_HANDLE=1"

rem Card memory, tuned for an RDNA4 card with 16 GB: fewer compares on the CPU, less spilled to RAM.
set "VICTORY_CARD_BUFFERS_MIN_KB=128"
set "VICTORY_CARD_BUFFERS_MB=1536"
set "VICTORY_RESIDENCY=1"

rem Series S output size. At 2560x1440 the Series S profile failed to create its final image (E_INVALIDARG).
set "VICTORY_OUTPUT=1920x1080"

rem --- SAFE or FAST ---
if /i "%MODE%"=="safe" (
  set "VICTORY_UNDER_WIDE=0"
  set "VICTORY_LAND_ECHO=0"
) else (
  set "VICTORY_THIN=1"
  set "VICTORY_JOIN_PARTS=8"
  set "VICTORY_UPLOAD_AHEAD=1"
)

rem --- Ray tracing ---
rem The title's own BVH builder stays off without RT; with RT it is turned on below.
set "VICTORY_BVH_BUILDER=0"
rem With RT: native DXR 1.1 ray tracing, see PORT-RT-NATIVO.md. The first run with it translates every
rem   shader again, minutes of a black or broken screen, and the shader cache grows by about 1 GB.
rem   The title's BVH builder runs, VICTORY_AMBIENT=0.8 keeps the stand-in for indirect light, and
rem   VICTORY_AMBIENT_RT=0.5,4 keeps the traced indirect light between 0.5 and 4 times the estimate.
rem   VIctory-Fast's keys (builder off, VICTORY_AMBIENT=0) blew the windows out white indoors in this
rem   line; this set was the one that looked right both indoors and outdoors.
rem Without RT: VICTORY_AMBIENT=0.8 is the stand-in for the indirect light the title would trace.
rem   VICTORY_WINDOWS_BAR_MB gives the title's windows up to 2048 MB of card memory through the BAR:
rem   about 5 ms less card time a frame on a 16 GB card. Only measured in runs of 1.5 minutes; if
rem   stutter, out-of-video-memory errors or a crash show in a long session, leave it out. Not used
rem   with RT: with both, the card hung after 4 minutes.
if "%RT%"=="1" (
  set "VICTORY_NATIVE_RT=1"
  set "VICTORY_BVH_BUILDER=1"
  set "VICTORY_AMBIENT=0.8"
  set "VICTORY_AMBIENT_RT=0.5,4"
) else (
  set "VICTORY_AMBIENT=0.8"
  set "VICTORY_WINDOWS_BAR_MB=2048"
)

rem --- Fewer draws a frame (the title's own level-of-detail settings) ---
rem With list calls written down, the frame is as long as the longest lists take to translate; fewer
rem draws are shorter lists. Remove a line, or set 0, to keep the title's own value.
rem   VICTORY_LOD_SCALE         distance drawn in detail (the title uses 1.0; 0.35 moderate, 0.25 strong; 0.05 to 1)
rem   VICTORY_SMALL_CULL        how small on screen a thing may be before it is left out (title: 1.0; 0.25 to 16)
rem   VICTORY_VEHICLE_LOD_BIAS  vehicles take simpler models sooner (title: 0; -0.9 to 4)
set "VICTORY_LOD_SCALE=0.35"
set "VICTORY_SMALL_CULL=2.5"
set "VICTORY_VEHICLE_LOD_BIAS=0.5"

rem 16x anisotropic filtering for the title's trilinear samplers (2 to 16; the Series S setting is 0).
rem The first run with it makes every pipeline again: a minute or so at a few fps, once.
rem Not used with RT: the RT runs were measured without it.
if not "%RT%"=="1" set "VICTORY_ANISOTROPY=16"

rem Above the title's 30 fps cap (target 60).
set "VICTORY_FRAME_INTERVAL_MS=16.667"
rem What the card writes to write-combined memory stays on the card (Belobug PR #477).
set "VICTORY_WC_NO_BACK=1"
rem New textures in slices of 16 ms per pass (default 250): fewer stalls in new areas.
set "VICTORY_TEXTURE_STAGE_MS=16"
set "VICTORY_TEXTURE_CATCHUP=0"
rem Texture blocks of 16 MiB, 4 made ahead, windows without a size cut at 64 KiB.
set "VICTORY_TEXTURE_BLOCK_MB=16"
set "VICTORY_RIPE_BLOCKS=4"
set "VICTORY_WINDOW_TAILS=1"
rem Bounds for the stand-in light: reflections (glowing eyes, white floors indoors) and particles.
set "VICTORY_REFLECT_MOST=0.5"
set "VICTORY_AMBIENT_ALPHA=4"
rem Presents wait for the display (tearing off): presenting without waiting measured slower here.
set "VICTORY_TEARING=0"

rem --- DualSense (ignored with other controllers) ---
rem L2 and R2: off, light, medium, strong, weapon (gives at the end),
rem   or feedback:ZONE0-9:FORCE1-8 / weapon:START2-7:END3-8:FORCE1-8. The resistance is fixed.
set "VICTORY_DS_L2=light"
set "VICTORY_DS_R2=medium"
rem The title's trigger motors as trigger vibration (0 turns it off), and its frequency in Hz.
set "VICTORY_DS_TRIGGER_RUMBLE=1"
set "VICTORY_DS_TRIGGER_HZ=40"
rem Controller vibration strength, 0 to 1 (0 turns it off).
set "VICTORY_DS_RUMBLE=1"

rem --- Optional: AMD FidelityFX upscaler and 2x frame generation (off by default) ---
rem Needs the DirectX 12 DLLs of AMD's FidelityFX SDK 2.x, from Kits\FidelityFX\signedbin
rem (amd_fidelityfx_loader_dx12.dll, amd_fidelityfx_upscaler_dx12.dll and
rem amd_fidelityfx_framegeneration_dx12.dll), which are not part of this repository.
rem To turn it on, set VICTORY_FFX_DIR to the folder holding them before running this script.
rem The title then uses FidelityFX, upscaler kind 7, at its own 2/3 scale and the frames shown are doubled.
if defined VICTORY_FFX_DIR (
  set "VICTORY_UPSCALER=7"
  set "VICTORY_FRAMEGEN=1"
)

rem --- Run ---
for /f %%t in ('powershell -NoProfile -Command "Get-Date -Format yyyy-MM-dd_HH-mm-ss"') do set "STAMP=%%t"
set "TAG=nort"
if "%RT%"=="1" set "TAG=rt"
set "LOG=%LOGS%\series-s-%TAG%-%MODE%-%STAMP%.log"
title VIctory Series S (%TAG%, %MODE%) - log in %LOG%
echo VIctory, Series S profile, %TAG%, %MODE%. Log: %LOG%
echo Memory: close browsers and other large programs before playing.
echo Controller: Xbox or DualSense (USB or Bluetooth). Keyboard: Enter = A, Backspace = B.
"%EXE%" run "%GAME_EXE%" --execute --console series-s > "%LOG%" 2>&1
set "RC=%ERRORLEVEL%"
rem Releases the DualSense triggers and stops its vibration even if the title stopped badly.
"%EXE%" pad-off >nul 2>&1
echo VIctory exited with code %RC%.
if not "%RC%"=="0" pause
exit /b %RC%
