# lugh-shell

The Lugh desktop shell: bottom panel, launcher, quick panel, notifications,
workspace overview, Customize, lock screen and wallpaper. It is QML (Qt 6.8)
shown as wlr-layer-shell surfaces on Hyprland. The Rust host (`src/`, cxx-qt)
loads `main.qml` and attaches the real backend (`crates/lugh-shell-core`) to
`Services`.

- Spec: [docs/specs/shell.md](../../docs/specs/shell.md); QML ↔ Rust bridge: [shell-bridge](../../docs/specs/shell-bridge.md)
- Look: [DESIGN-SYSTEM](../../docs/DESIGN-SYSTEM.md), [lugh-mode](../../docs/design/lugh-mode.md)
- Compositor config, keybindings and session units (`hypr/`, `session/`): [docs/dev/hyprland.md](../../docs/dev/hyprland.md)
- Performance budget and measurements: [docs/dev/shell-performance.md](../../docs/dev/shell-performance.md)

## Layout

```
ui/shell/
├── src/                Rust host (cxx-qt)
├── hypr/  session/     Hyprland config and session files (see hyprland.md)
└── qml/
    ├── main.qml        production root: one layer-shell window per surface
    ├── preview.qml     dev preview: the whole desktop in one window
    ├── preview/        preview-only helpers (mock windows, Check.qml load harness)
    ├── demos/          one small demo scene per surface
    ├── tests/          QML tests
    └── Lugh/Shell/     the Lugh.Shell module
        ├── Services.qml       system state: mock by default, live after attach(backend)
        ├── ShellState.qml     which overlay is open, panel/tray rects
        ├── ShellSettings.qml  user settings (~/.config/lugh/lugh-shell.conf)
        ├── backend/           WsBackend.qml: dev backend over WebSocket
        └── one directory per surface (panel/, launcher/, controlcenter/, …)
```

Shared components come from `Lugh.UI` in `ui/components/`
([API](../components/API.md)). QML import paths: `ui/components` and
`ui/shell/qml`.

## Build and run

| Command | What it does |
|---|---|
| `make shell` | Builds `lugh-shell` in the trixie Qt container → `out/bin/lugh-shell`. |
| `make preview ARGS="…"` | The whole desktop in one normal window, on any machine (`scripts/shell-preview.sh`). |
| `make shots` | Stills, light + dark × every state → `out/shots/<theme>-<state>.png`. Narrow with `SHOTS_STATES="none lock" SHOTS_THEMES=dark`. |
| `scripts/shell-motion.sh` | Motion contact sheets → `out/motion/`: frames grabbed over 900 ms after each trigger, tiled in time order. Needs ImageMagick. |
| `make qml-check` | Loads every demo, every `Lugh.Shell` type, every preview state and `main.qml` headless; fails on any QML warning. |
| `scripts/shell-run.sh` | `main.qml` as real layer-shell surfaces. Hyprland only. |
| `scripts/shell-run.sh --nested [secs]` | `main.qml` in a headless nested KWin; prints first frame, RSS, idle frames and CPU. Safe on a KDE host. |
| `scripts/shell-run.sh --nested-exec [WxH] -- cmd…` | Any command in a headless nested KWin (shots and motion use it). |

`LUGH_SHELL_BIN=out/bin/lugh-shell` makes `shell-run.sh` use the Rust host
instead of `qml6`. Shots, motion and nested runs never touch the live desktop.

Preview and nested runs use a throwaway `XDG_CONFIG_HOME` and pass
`--dev-config`, so `~/.config/lugh/lugh-shell.conf` is never written
(`LUGH_DEV_CONFIG=keep` uses the real one).

### Preview options

```
scripts/shell-preview.sh [--width 1440] [--height 900] [--dark]
    [--accent amber|teal|green|blue|red|graphite] [--reduce-motion]
    [--state none|launcher|controlcenter|notifications|menu|lock|osd|toast]
    [--query <text>] [--page wifi|bluetooth|sound|power]
    [--kind volume|brightness|mic|caps|layout|airplane] [--value 0..1]
    [--backend ws://127.0.0.1:7777]
    [--screenshot <out.png>] [--measure]
```

The mock lock screen unlocks with password `lugh`. Keys: Meta+Space or
Ctrl+Space launcher, Ctrl+C quick panel, Ctrl+N notifications, Ctrl+Tab
overview, Ctrl+, Customize, Ctrl+L lock, Ctrl+B focus panel, Ctrl+D dark, Esc
closes.

To preview against this machine's real Wi-Fi, sound, battery and apps:

```
cargo run -p lugh-shell-devd            # serves ws://127.0.0.1:7777
scripts/shell-preview.sh --backend ws://127.0.0.1:7777
```

If the server doesn't answer within 1.5 s the preview stays on the mock.

## Surface contract

`main.qml` and `preview.qml` create each surface by name
(`Qt.createComponent("Lugh.Shell", type)`), so a broken surface logs one
warning and the rest still runs. There is no OSD surface: the panel's tray is
the OSD.

| Surface | Exposes | Layer · anchors · zone · keyboard · namespace |
|---|---|---|
| `Wallpaper` | `dark`, `blurred`, `source` | background · all · −1 · none · `lugh-wallpaper` (every screen) |
| `Panel` | `exclusiveZone`, `inputRects`, `menuOpen`, `focusPanel()`; the publishing panel writes its geometry to `ShellState` | top · bottom+left+right · `exclusiveZone` · on-demand while `menuOpen` · `lugh-dock` (every screen) |
| `LughMenu`, `Launcher`, `ControlCenter`, `NotificationCenter`, `Overview`, `Customize` | `shown` (open or animating out), `wantsKeyboard` | overlay · all · −1 · exclusive while `wantsKeyboard` · `lugh-menu`, `lugh-launcher`, `lugh-controlcenter`, `lugh-notification-center`, `lugh-overview`, `lugh-customize` (active screen) |
| `NotificationPopups` | `shown`, `inputRects` | overlay · top+right · 0 · none · `lugh-notifications` (active screen) |
| `LockScreen` | `shown`, `wantsKeyboard` | overlay · all · −1 · exclusive · `lugh-lock` (every screen) |

How `main.qml` wires them:

- **Backend.** `Services.attach(LughBackend)` runs before any surface exists
  when the host provides `LughBackend`; under plain `qml6` the mock stays.
- **Start-up.** Wallpaper and Panel are created synchronously and the panel's
  first frame calls `Services.shell.ready()`. Other surfaces follow one per
  idle turn; `--lazy-overlays` creates each on first open instead. If the
  session is already locked, the lock is mapped before the desktop.
- **Overlays** are mapped only while `shown`.
- **Input regions** are set through `LughNative.setInputRegion` at most once
  per frame. Without the host, transparent areas take clicks.
- **Low power.** While `Services.shell.lowPower` is true, transparency and
  motion are forced off; the user's values come back afterwards.
- **Screens.** Wallpaper, Panel and LockScreen exist per screen (tracked by
  name, so hot-plug touches only that screen) and sit at their output's
  origin. Overlays go to the active screen; only the active output's panel
  publishes `ShellState` geometry.
- **Keyboard panel.** Super+B (`FocusPanel`) gives the active panel the
  keyboard: arrows/Home/End/Tab move, Enter/Space activate, Menu or Shift+F10
  open the context menu, Esc returns focus to the previous window.
- **Auto-hide** (`ShellSettings.panelAutohide`): zone 0, the panel slides
  away while a window overlaps it, a 4 px edge strip reveals it.
- **Dev flags** after `--`: `--dark`, `--accent <name>`, `--reduce-motion`,
  `--dev-config`, `--wallpaper-dir <url/>`, `--lazy-overlays`, `--no-media`,
  `--idle-report <s>`.

## LayerShellQt limits

The shell uses only what layer-shell-qt 6.3 (Debian trixie, Qt 6.8) exposes to
QML: `layer`, `anchors`, `exclusionZone`, `keyboardInteractivity`, `scope`,
`screenConfiguration`. Newer properties (`wantsToBeOnActiveScreen`) are
feature-detected. `margins` can't be set from QML on Qt 6.8, so the toasts
carry their 10 px offset as transparent padding outside their input region.

Gaps that need the Rust/C++ side:

1. **Lock screen.** `LockScreen` is an exclusive overlay, not
   `ext-session-lock-v1`, so a shell crash unlocks. Production needs the real
   protocol (spec FR-6).
2. **GPU memory.** `setPersistentGraphics(false)` on overlay windows would free
   their GPU memory while unmapped.
3. **Margins.** Setting them from C++ would replace the toasts' padding.

## Glass

On Hyprland, glass surfaces get real compositor blur (layer rules on the
namespaces above). The preview fakes it with a pre-blurred copy of the
wallpaper as `Theme.backdrop`; production never loads that copy.
