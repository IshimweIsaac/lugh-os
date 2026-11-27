# Shell performance: start-up, memory, idle

Budget (spec NFR-1): first frame ≤ 400 ms, RSS ≤ 150 MB (target 120), zero
CPU when idle.

**Status (2026-11-11, dev host): idle is met; RSS and first frame are not.**
Both misses are dominated by the dev host's floor (an empty Qt Quick window
costs 104–118 MB and ~400 ms there), so they must be re-measured on the target
(trixie, Qt 6.8, the Rust host) before more work goes into them.

## Method

```
scripts/shell-run.sh --nested 10 -- --no-media          # reference run
scripts/shell-run.sh --nested 3 -- --lazy-overlays
LUGH_SHELL_BIN=out/bin/lugh-shell scripts/shell-run.sh --nested 10   # Rust host
```

`--nested` runs `main.qml` in a headless `kwin_wayland --virtual` with the
production environment, lets it settle 3 s, then watches it idle and prints:

- **first frame**: ms from `exec` to the panel's first `frameSwapped`;
- **RSS** at idle and peak (anonymous / file-backed / shmem) and thread count;
- **idle frames** per layer window (`main.qml --idle-report <s>`);
- **idle CPU** of the process over the same window;
- QML warnings, which fail the run.

Knobs: `LUGH_NESTED_GPU=mesa|default` (default `mesa`: forces Mesa through
glvnd; without it NVIDIA hosts add 25–100 MB per GL process),
`LUGH_NESTED_OUTPUTS=n`. The floor is an empty `Window` run the same way via
`--nested-exec`.

## Numbers (2026-11-11)

Intel UHD 630 (Mesa), 1440×900, `MALLOC_ARENA_MAX=2`, threaded render loop,
OpenGL RHI, warm QML disk cache. The host was heavily loaded, so first-frame
times are a range; RSS is stable to ±2 MB; frames and CPU are exact.

| Run | First frame | RSS (anon + file) | Idle |
|---|---|---|---|
| Floor: empty Qt Quick window | 390–470 ms | 104–118 MB (20–24 + 84–94) | — |
| `main.qml`, nothing playing | 1030–3130 ms | **213 MB (92 + 121)** | **0 frames, ≤ 10 ms CPU in 10 s** |
| `main.qml`, mock media playing | ~1080 ms | 214 MB | 15 frames in 5 s (tray equalizer, every 320 ms), 30 ms CPU |
| `main.qml --lazy-overlays` | ~990 ms | 171 MB (53 + 118) | 0 |
| `main.qml`, two outputs | 690–1160 ms | 243 MB | 0 |

Alternatives measured (earlier frame, same host), none adopted:

| Option | Effect |
|---|---|
| `QT_QUICK_BACKEND=software` | ~60 MB less, no GPU driver in the process; animation cost moves to the CPU. The candidate no-GPU fallback. |
| `QSG_RENDER_LOOP=basic` | 3 threads fewer, same RSS, animations share the GUI thread. |
| `QSG_RHI_BACKEND=vulkan` | +30 MB, slower start. |
| Non-KDE platform theme | −10 to −14 MB. The Lugh session should not load KDE's platform theme. |
| QML disk cache off/on | Difference within noise: compiling isn't what the first frame waits for. |
| `MALLOC_*` tuning beyond `MALLOC_ARENA_MAX=2` | ≤ 3 MB. |

## What the frame does

- Only Wallpaper and Panel are created before the first frame; overlays
  follow one per idle turn (or on first open with `--lazy-overlays`).
- Unmapped overlays render nothing.
- One wallpaper texture per screen at screen size; production never loads the
  pre-blurred copy.
- Input regions are updated at most once per frame.
- Environment set by `shell-run.sh` (not yet copied into the session unit):
  `QSG_RHI_BACKEND=opengl`, `QSG_RENDER_LOOP=threaded`, `MALLOC_ARENA_MAX=2`,
  `QT_WAYLAND_DISABLE_WINDOWDECORATION=1`, `QML_DISK_CACHE_PATH`.

## Where the memory goes

1. **File-backed (~120 MB):** Qt, Mesa and LLVM mapped in; ~90 MB of it is the
   floor and shared with every other Qt/Mesa process. RSS overstates the
   shell's real cost; PSS or anonymous memory would be a fairer budget figure.
2. **Anonymous (+70 MB over the floor):** one GL context and render thread per
   mapped window, the wallpaper texture (~5 MB at 1440×900, ~33 MB at 4K),
   glyph caches, and the QML engine with every surface instantiated.
3. **Eager overlays (~40 MB)**, the difference `--lazy-overlays` makes.
4. **First frame (~300–600 ms over the floor):** creating and first-rendering
   Wallpaper and Panel. Next levers are on the Rust/C++ side: ahead-of-time
   compiled QML, a pipeline cache, and non-persistent graphics on overlays.

## Open

- Re-measure on the target (ISO in QEMU, or a trixie container with
  `LUGH_SHELL_BIN`).
- Decide whether RSS or PSS/anonymous is the budget figure.
- Decide whether `--lazy-overlays` becomes the default, at least in low-power
  mode or for Customize.
