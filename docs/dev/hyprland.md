# Hyprland: the interim compositor

Phases 1–4 run `lugh-shell` on Hyprland (ADR-012). Sources: `ui/shell/hypr/`
(compositor config) and `ui/shell/session/` (session launcher and units), both
shipped by the `lugh-session` package.

## Version and config language

Lugh targets **Hyprland 0.55 from trixie-backports** (not in trixie itself),
with `xdg-desktop-portal-hyprland` from backports. The config is also verified
on 0.57 (sid). No Lugh rebuild of Hyprland is needed.

Since 0.55 the config language is **Lua** (`hl.*` API); 0.57 removed the old
hyprlang `.conf` format. Things that differ from older Hyprland guides:

- Rules: `hl.window_rule{…}` / `hl.layer_rule{…}`, not `windowrulev2` / `layerrule`.
- `hyprctl dispatch` takes Lua: `hyprctl dispatch 'lugh.tiling.toggle'`.
- Start with `start-hyprland -- --config …` (the watchdog), not `Hyprland`.
- Don't call `hl.timer()` at the top level: 0.57 crashes in `--verify-config`.
- Spring curves aren't used yet: the field name changed between 0.55 and 0.57.

Mode presets written by the shell or settings daemon are Lua files in
`~/.config/lugh/generated/`, applied with `hyprctl reload config-only`.

## Layout

```
ui/shell/hypr/              -> /usr/share/lugh/hypr/
├── lugh.lua                entry point; finds its own dir, so it also runs from a checkout
├── conf.d/                 00-env, 10-look, 20-animations, 30-performance, 40-input,
│                           50-rules, 60-binds, 70-session; low-power.lua (opt-in)
├── lugh/                   Lua modules: shell (D-Bus calls), tiling, titlebars,
│                           window (snap, clamp, minimize, Alt+Tab), workspaces (grid)
├── scripts/                launch.sh, media-key.sh, low-power.sh, toggle-tiling.sh,
│                           verify-config.sh
└── lugh-portals.conf       -> /usr/share/xdg-desktop-portal/
ui/shell/session/           lugh-session, lugh.desktop, systemd user units,
                            space.lugh.Shell1 D-Bus activation file, toolkit defaults (xdg/)
```

Load order: `conf.d/` in order → `low-power.lua` if flagged →
`~/.config/lugh/generated/hyprland-{mode,bindings}.lua` →
`~/.config/lugh/hypr/user.lua` (user overrides, full `hl` API). Missing
optional files are skipped; errors show in Hyprland's error bar.

`user.lua` can use the global `lugh` table, e.g. `lugh.apps.terminal = "kitty"`,
`lugh.workspaces.set_grid(r, c[, wrap])`, or
`lugh.rules.shell_noanim:set_enabled(false)`.

Layer rules: every `lugh-*` namespace has compositor animation off (the QML
animates itself). Glass namespaces (`lugh-dock` = the bottom panel, launcher,
overview, customize, controlcenter, notifications, notification-center, menu)
get blur with `ignore_alpha 0.55`, so baked QML shadows aren't blurred.
`lugh-wallpaper` and `lugh-lock` get no blur.

## Keybindings (Lugh mode)

"D-Bus" means a call to `space.lugh.Shell1` at `/space/lugh/Shell1` on the
session bus.

| Keys | Action |
|---|---|
| Super+Space | Launcher (D-Bus `ShowLauncher ""`) |
| Super+Tab, 4-finger swipe up | Overview (`ShowOverview`) |
| Super+C | Quick panel (`ToggleControlCenter`) |
| Super+N | Notification center (`ToggleNotificationCenter`) |
| Super+B | Keyboard focus to the panel (`FocusPanel`) |
| Super+L | Lock (`loginctl lock-session`; the shell handles logind's `Lock`) |
| Print / Shift+Print / Alt+Print | Screenshot area / screen / window (`Screenshot`) |
| Alt+Tab, Alt+Shift+Tab | Next / previous window |
| Alt+\` | Next window of the same app |
| Super+Q, Alt+F4 | Close |
| Super+M | Minimize (to `special:minimized`; the panel restores it) |
| Super+↑ / Super+F | Maximize / fullscreen (toggle) |
| Super+← / → | Snap to half (floating) or move focus (tiled) |
| Super+Shift+arrows | Move window |
| Super+T | Toggle tiling on this workspace |
| Ctrl+1…9, Ctrl+Shift+1…9 | Go to / send window to workspace (inside the grid) |
| Super+Ctrl+arrows (+Shift) | Neighbouring workspace in the grid (default 2×2) (taking the window) |
| Super+scroll, 3-finger swipe | Next / previous workspace |
| Ctrl+Alt+T / Super+E | Terminal (`xdg-terminal-exec`, else foot) / Files (pcmanfm-qt) |
| Super+, / Ctrl+Shift+Esc | Settings / Tasks, falling back to the quick panel / launcher until those apps exist |
| Super+drag | Move (left) / resize (right) |
| Volume, mic, brightness, media, Caps Lock | Change the value and show the OSD (`media-key.sh` → `ShowOSD`); work on the lock screen |

Apps start through `scripts/launch.sh`, which runs them in an
`app-lugh-<id>-<rand>.scope` (ADR-015).

`ShowOSD(s kind, d value)` kinds: `volume` (0–1.5), `volume-muted`,
`microphone` (1/0), `brightness`, `kbd-brightness` (0–1), `caps-lock` (1/0).
Tiling changes are announced on socket2 as `custom>>lugh-tiling,<ws>,<0|1>`.

## Look

- Gaps 6 inner / 10 outer, rounding 14, no border in Lugh mode; shadow range
  24 at 18 % / 10 % black. Values follow DESIGN-SYSTEM.
- Blur on layer surfaces only; every window gets `no_blur`.
- Every window floats, centered, at its requested size. Picture-in-picture is
  pinned bottom right.
- Animations use one bezier, `cubic-bezier(0.2, 0, 0, 1)`, 150–300 ms, exits
  shorter than entrances, no overshoot (see `conf.d/20-animations.lua`).

**Title bars.** Hyprland answers every xdg-decoration request with "server
side" but draws nothing, so Lugh ships `lugh-hyprbars`: hyprbars built against
the exact archive Hyprland and patched to draw only on windows that don't
decorate themselves. `lugh/titlebars.lua` loads and themes it (26 px, Inter,
colours from `desktop.toml`, button order from `[shell] titlebarButtons`) and
the shell reloads the config when those change. Without the plugin (or with
`LUGH_TITLEBARS=0`) nothing loads and Qt keeps client-side decorations.
GTK/libadwaita and Firefox draw their own header bars (Lugh's `gtk.css` makes
GTK's compact); Qt, foot, mpv, VLC and X11 apps get the Lugh bar; Chromium and
Electron get it with "Use system title bar".

## Performance

Each setting is commented in `conf.d/30-performance.lua`. The main ones:
`debug.vfr` (idle draws 0 frames), full damage tracking, direct scanout and
VRR for fullscreen games, no Hyprland wallpaper/logo, `background_color` set
to Theme `bg` (no black flash while the shell restarts), cached blur, hardware
cursors, `xwayland.force_zero_scaling`, and
`misc.allow_session_lock_restore` so a restarted shell can take over the lock.

**Low-power profile** (`conf.d/low-power.lua`): no blur, shadows or
animations. It loads when `$XDG_RUNTIME_DIR/lugh/hypr-low-power` exists or
`LUGH_LOW_POWER=1`. `scripts/low-power.sh on|off|toggle|status` sets the flag
and runs `hyprctl reload config-only` (not `hyprctl keyword`, which a reload
would undo). On software rendering, `lugh-session --ready` sees llvmpipe in
Hyprland's log, turns low power on, exports `LUGH_LOW_POWER=1` to the shell
(opaque panels, reduced motion) and lifts the shell's memory limits for that
login. `LUGH_LOW_POWER=0` disables the detection.

**Per-workspace tiling** (Super+T or `toggle-tiling.sh`): adds a tiling rule
for the workspace, tiles its windows, remembers it in
`$XDG_RUNTIME_DIR/lugh/hypr-tiled-workspaces` across reloads, and emits the
socket2 event. Toggling back floats and centers them.

## Session

```
greetd ─► lugh-session  (wayland-sessions/lugh.desktop)
          ├─ exports XDG_CURRENT_DESKTOP=Lugh:Hyprland, LUGH_SESSION=1, …
          ├─ runs start-hyprland -- --config /usr/share/lugh/hypr/lugh.lua
          │    └─ 70-session.lua ─► lugh-session --ready
          │         ├─ imports an explicit variable list into the user manager
          │         └─ starts lugh-session.target (BindsTo graphical-session.target,
          │            Wants lugh-shell.service and xdg-desktop-autostart.target)
          └─ on exit: stops the target and app scopes, unsets display variables
```

- `Lugh` comes first in `XDG_CURRENT_DESKTOP` so portals read
  `lugh-portals.conf` (ADR-020: hyprland for ScreenCast/Screenshot/
  GlobalShortcuts, gtk for the rest, gnome-keyring for Secret).
- The compositor is not a systemd unit: `lugh-session` runs it and waits,
  which keeps seat handling with the login session. Its output goes to the
  journal as `lugh-hyprland`.
- `lugh-shell.service` is `Type=dbus`, `Restart=always` (a plain SIGTERM must
  restart it too), higher CPU/IO weight than apps, `MemoryHigh=300M` and
  `MemoryMax=450M` as a leak tripwire. D-Bus activation means a keybind
  pressed during a restart is queued, not lost.
- The polkit agent lives in the shell.

Runtime dependencies are declared in `packaging/lugh-session/debian/control`.

## Testing

```sh
ui/shell/hypr/scripts/verify-config.sh       # local Hyprland, else trixie-backports in a container
ui/shell/hypr/scripts/verify-config.sh sid   # Hyprland 0.57
```

This catches syntax errors and unknown options, rules, animation leaves and
key names, but doesn't run bind callbacks.

Nested inside another Wayland desktop:
`Hyprland --config "$PWD/ui/shell/hypr/lugh.lua"`. Without `LUGH_SESSION=1`
it leaves the host's systemd and D-Bus environment alone; start the shell
yourself from a terminal inside it. Click into the window so the host doesn't
grab Super.

The full session is driven in QEMU by `make test-desktop`
([testing-desktop](testing-desktop.md)).

## Known limitations

- Snap halves derive the usable area from the `lugh-dock` layer (the Lua API
  exposes no reserved area); with auto-hide, snapped windows still leave a gap.
- `lugh-hyprbars` must be rebuilt whenever backports moves Hyprland; until
  then apt holds Hyprland back and the ISO build fails.
- Minimize is a special workspace; Hyprland has no minimized state.
- Ctrl+1…9 shadows apps' own Ctrl+number shortcuts (browser tabs). To revisit
  with user testing.
- Title bars still differ by toolkit until lugh-compositor (Phase 5).
- `force_zero_scaling` makes XWayland apps crisp but small on HiDPI.
