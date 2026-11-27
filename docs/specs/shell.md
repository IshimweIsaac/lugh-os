# Lugh Shell — Spec

> Status: **Draft** (Lugh mode partly implemented in Phase 1, see [release note](../releases/phase-1.md)) · Owner phases: **1** (Hyprland, Lugh mode), **2** (Classic + Focus, best effort), **5** (complete on lugh-compositor) · Related ADRs: ADR-004, ADR-006, ADR-010, ADR-012, ADR-014, ADR-015, ADR-020, ADR-021, ADR-026, ADR-027, ADR-028, ADR-029

## Purpose

Everything on the desktop that isn't an app window: panel, launcher, quick panel, notifications, OSDs, overview, Customize, tray, polkit dialog, Alt+Tab, lock screen and greeter. One QML process (`lugh-shell`) renders it in the modes of [DESIGN-SYSTEM](../DESIGN-SYSTEM.md) §8. Lugh mode follows [design/lugh-mode.md](../design/lugh-mode.md) (ADR-028).

Code: QML in `ui/shell/qml/Lugh/Shell/` (one directory per surface), the cxx-qt host in `ui/shell/src/`, all system services in `crates/lugh-shell-core` (Qt-free). QML and core talk through the JSON bridge in [shell-bridge.md](shell-bridge.md) (ADR-027). Hyprland config (Lua, ADR-026) lives in `ui/shell/hypr/`; session units in `ui/shell/session/`. How to run and preview: [ui/shell/README.md](../../ui/shell/README.md).

## Requirements

### Functional
- **FR-1** Implements every component in §Components for the modes marked there.
- **FR-2** Mode switch (`space.lugh.Settings1.SetMode`) changes the layout live in ≤ 300 ms without logout, keeping windows, notifications and tray items.
- **FR-3** Launcher search covers apps, Windows-name aliases, settings, open windows, files, calculator/units, `>` commands, and Store (§Launcher).
- **FR-4** Implements `org.freedesktop.Notifications` 1.2 and StatusNotifierItem (watcher + host).
- **FR-5** Provides the session's polkit authentication agent.
- **FR-6** Lock screen survives a shell crash: the session comes back locked (ADR-029; `ext-session-lock-v1` later).
- **FR-7** The greeter (`lugh-greeter`) authenticates through greetd and starts the Lugh session (ADR-014).
- **FR-8** Runs on Hyprland (Phases 1–4) through a compositor adapter, and on lugh-compositor (Phase 5+) through `lugh-shell-v1` (ADR-012).
- **FR-9** Every shell action is reachable over D-Bus (`space.lugh.Shell1`), so keybinds, scripts and apps can trigger it.
- **FR-10** All shortcuts are configurable in `desktop.toml`; each mode ships a preset.

### Non-functional
- **NFR-1** Shell RSS ≤ 120 MB idle with 10 windows; start to first frame ≤ 400 ms.
- **NFR-2** Animations hold the refresh rate on a mid-range iGPU. Launcher takes keystrokes immediately (≤ 100 ms); results stream in.
- **NFR-3** App, settings and window results ≤ 30 ms per keystroke. Store and file results are async and never block.
- **NFR-4** Every component is keyboard-navigable with AT-SPI roles and names; reduce-motion respected; AA contrast on glass surfaces.
- **NFR-5** No network access except Store search through `lugh-stored`, which can be turned off.
- **NFR-6** On software rendering (llvmpipe) the session switches to low power: no blur, shadows or compositor animations, opaque panels, reduced motion.

## Components

| Component | Lugh | Classic | Focus | Phase |
|---|---|---|---|---|
| Bottom panel (start, workspaces, apps, tray, clock) | ✓ | — | thin top bar | 1 ✓ |
| Quick panel (clock, calendar, toggles, sliders, media, notifications) | ✓ | — | — | 1 ✓ |
| Customize (shell settings sheet) | ✓ | — | — | 1 ✓ |
| Launcher | ✓ | inside Start | runner variant | 1 ✓ |
| Notification toasts + center | ✓ | ✓ | ✓ | 1 ✓ |
| OSDs | ✓ | ✓ | ✓ | 1 ✓ |
| Lock screen | ✓ | ✓ | ✓ | 1 ✓ (no idle lock yet) |
| Greeter | ✓ | ✓ | ✓ | 1 ✓ |
| Workspace overview / Task View | ✓ | ✓ | optional | 1 (grid), 5 (live, gestures) |
| Polkit agent dialog | ✓ | ✓ | ✓ | 1 (open) |
| Tray (StatusNotifierItem) | ✓ | ✓ | ✓ | 1 (open) |
| Alt+Tab | ✓ | ✓ | ✓ | 1 (icons), 5 (thumbnails) |
| Taskbar + Start menu | — | ✓ | — | 2 |
| Screenshot UI | ✓ | ✓ | ✓ | 1 (D-Bus `Screenshot`), 2 (UI) |
| Desktop icons | — | optional | — | open question |

### Bottom panel (Lugh mode)
One panel along the bottom edge, floating pill or full-width strip (`ShellSettings`); there is no top bar.
- **Left:** start button (Lugh menu: About, Settings, Store, Customize…, Lock, Log out, Restart, Shut down), optional search button, workspace grid indicator (click → overview; wheel switches).
- **Middle:** pinned apps, running unpinned apps, Trash. Running = dot under the icon plus a count badge for several windows (never color alone). Click launches, focuses or cycles windows; right-click lists windows, Pin, Quit and `.desktop` actions. Optional auto-hide and magnify. No global menu (no Wayland standard).
- **Right:** tray items (keyboard layout, network, volume, battery; each can be hidden) and the clock. The clock opens the **quick panel**.
- Right-click on empty space: Customize Panel…, Auto-hide, Floating, Magnify, alignment.
- **Keyboard:** Super+B (`FocusPanel`) moves focus into the panel; arrows/Home/End/Tab move, Enter/Space activate, Menu or Shift+F10 opens the context menu, Esc returns focus.
- One panel per output; overlays follow the focused output. Bridge apps show their Windows icon; quarantined apps a shield badge.

### Customize
Full-screen sheet with search and sections: Appearance, Panel, Clock & tray, Quick panel, Workspaces (rows × cols, wrap), Windows (title-bar buttons), Motion. Writes `~/.config/lugh/lugh-shell.conf` (`ShellSettings`) and applies live.

### Quick panel (control center)
Toggle tiles: Wi-Fi (NetworkManager), Bluetooth (BlueZ), Airplane mode, Do Not Disturb, Dark mode, Night light, Power profile, Keep awake (logind `idle` block inhibitor), Screen record, Keyboard layout. Sliders: volume with output picker and per-app volumes (PipeWire), microphone, brightness (logind). Plus battery, MPRIS media controls, calendar (foldable to one week) and the newest notifications. It shrinks to fit the screen (tighter spacing, folded calendar, fewer notifications) instead of scrolling. A missing service hides or disables its tile with the reason.

### Launcher
Super+Space (Lugh, Focus) or typing in Start (Classic). Groups in order: Apps, Calculator, Settings, Open windows, Files, Run, then Store. Ranked by match × frequency × recency; history in `$XDG_STATE_HOME/lugh/launcher-history.json` (clearable).

| Provider | Source |
|---|---|
| Apps | XDG `.desktop` entries (incl. Flatpak and Bridge); fuzzy on name, generic name, keywords, translations |
| Windows aliases | built-in table merged with `/usr/share/lugh/launcher/aliases.toml` ("control panel" → Settings, "task manager" → Tasks, "cmd" → Terminal, …) |
| Settings | `/usr/share/lugh/settings/search-index.json` from [settings](settings.md); opens the exact page |
| Open windows | compositor toplevels ("Switch to …") |
| Files | recent files and name search in `$HOME`; no content indexing |
| Calculator & units | built-in Rust evaluator (`= 2^10`, `5 km in mi`); currencies only from cached rates, never fetched silently |
| Commands | `>` prefix runs in a terminal |
| Store | `space.lugh.Store1.Search` ([store](store.md)) after ≥ 3 chars, debounced 250 ms; can be turned off |

Keys: ↑/↓ select, Enter open, Ctrl+Enter location/details, Tab cycles groups, Esc closes. A failing provider hides its group and logs; never a modal.

### Notifications
- Server supports actions, inline reply, images, urgency, `replaces_id`, `resident`, `transient`.
- Toasts stack (max 3); critical stay until dismissed, others time out (`notifications.popup_timeout_ms`, default 5 s, paused on hover).
- Center: history grouped by app, Clear all, per-app mute (`notifications.per_app`), Do Not Disturb (manual, scheduled, or automatic for fullscreen apps).
- Lock screen shows the count only.

### OSDs
Volume, brightness, mic mute, caps lock, keyboard layout, mode switch, airplane mode. In Lugh mode the center island doubles as the OSD (ADR-028). Announced to screen readers. Media keys reach it through `ShowOSD`.

### Polkit agent
`org.freedesktop.PolicyKit1.AuthenticationAgent`. Shows the requesting app's icon and name, the action, and for `space.lugh.*` actions a plain-language detail ("Lugh Tasks wants to edit *nginx.service*"). Password focused; fingerprint if enrolled. The requester comes from the polkit subject, so prompts can't be spoofed.

### Alt+Tab and overview
- Alt+Tab / Alt+Shift+Tab over the current workspace (configurable: all); Alt+\` cycles windows of one app. Phase 5 adds live thumbnails (`ext-image-copy-capture`).
- Lugh workspaces form a rows × cols grid (default 2 × 2, set in Customize). Super+Tab opens and closes the overview of the grid with windows and a search filter; drag windows between workspaces. Windows on workspaces outside the grid show in an "Other workspaces" strip. Super+Ctrl+arrows move between neighbours (add Shift to take the window); Super+scroll steps through the grid and wraps only with *Wrap* on. Shrinking the grid keeps windows; they move to the strip.
- Classic: Task View with the same data. Focus: off by default.

### Lock screen
- Triggered by Super+L, logind `Lock`, idle timeout and before suspend (idle and suspend lock are not implemented yet).
- Shows blurred wallpaper, clock, date, battery, notification count and the password field; authenticates through PAM.
- Phase 1 (ADR-029): an overlay-layer surface with exclusive keyboard on every output. The locked state is persisted in `$XDG_RUNTIME_DIR/lugh/locked`, so a restarted shell shows the lock first. Alt+Tab, overview and shortcuts are off while locked; no notification content or private-browsing artwork.

### Greeter (`lugh-greeter`)
- Runs under greetd inside `cage` (Phases 1–4), later `lugh-compositor --greeter`. QML in `ui/greeter/`, greetd IPC and user/session discovery in `crates/lugh-greetd`.
- User list with avatars (username field with > 10 users or when hidden by the admin), password, keyboard layout, accessibility menu, power buttons. Session picker only when more than one session is installed.

## Design

### Window-manager backend
The core holds a `CompositorAdapter` trait object (module `lugh_shell_core::wm`): snapshot + event stream into the `wm` models, plus requests (activate, close, switch/move workspace, toggle floating, toggle workspace tiling, reload). Phases 1–4 use the Hyprland adapter (IPC sockets); Phase 5 swaps in a `lugh-shell-v1` client with the same trait.

| Capability | Hyprland (Phases 1–4) | lugh-compositor (Phase 5+) |
|---|---|---|
| Toplevels, workspaces | Hyprland IPC + event socket | `ext-foreign-toplevel-list`, `ext-workspace-v1`, `lugh_window_v1` |
| Mode apply | Lua config in `ui/shell/hypr/` (layout, gaps, binds) | `lugh_shell_manager_v1.set_mode` |
| Title bars | `lugh-hyprbars` (server-side, buttons in `[shell] titlebarButtons` order) for apps that leave the frame to the compositor; GTK/libadwaita/Firefox draw their own with `gtk-decoration-layout` set from the same order ([dev/hyprland.md](../dev/hyprland.md)) | compositor-drawn SSD |
| Quarantine marks | none (Shield uses a notification + badge) | `lugh_window_v1` marks, compositor border |
| Thumbnails | none | `ext-image-copy-capture` |

Surfaces are wlr-layer-shell: panel on `top` with an exclusive zone; launcher, quick panel and overview on `overlay`.

### Mode switching
1. `lugh-settingsd` persists `desktop.mode` and has the compositor apply the mode (layout policy, decorations, binding preset) before emitting `ModeChanged`.
2. The shell builds the new mode's composition off-screen and cross-fades (≤ 300 ms; 100 ms fade with reduce-motion).
3. Survives a switch: pinned apps (per-mode lists), notification history, tray registrations, launcher history.
4. If applying fails nothing changes and a toast says why.

Only Lugh mode exists today; Classic currently shares the Lugh binding preset.

### D-Bus `space.lugh.Shell1` (session bus, `/space/lugh/Shell1`)
Methods: `ShowLauncher(s query)`, `ToggleLauncher()`, `ShowStartMenu()` (launcher outside Classic), `ToggleControlCenter()`, `ToggleNotificationCenter()`, `ToggleLughMenu()`, `ShowOverview()` (toggles), `FocusPanel()`, `CloseAll()`, `ShowOSD(s kind, d value)`, `Screenshot(s mode)` (`area` | `screen` | `window`; result posted as a notification), `Lock()`, `SetLowPower(b on)`. Signals: `Ready()` (first frame; also prints the CI marker), `ModeApplied(s mode)`. Hyprland keybinds call it through `busctl`. The service module documents the exact mapping to QML.

### Configuration
`~/.config/lugh/desktop.toml` (schema in [settings](settings.md); parsed by `lugh_shell_core::config`) holds `appearance`, `desktop`, `dock`, `bar`, `notifications`, `accessibility` and `bindings.{lugh,focus,user}`. Bad values fall back to defaults with a warning; unknown keys are kept on write. Binding actions use `shell.*`, `wm.*`, `session.*` and `exec`; Phases 1–4 translate them to Hyprland binds, Phase 5 hands them to the compositor. Shell-only look settings (Customize) live in `lugh-shell.conf`.

## Default shortcuts

| Action | Lugh | Classic | Focus |
|---|---|---|---|
| Launcher | Super+Space | Super (tap) | Super+Space |
| Overview / Task View | Super+Tab | Super+Tab | Super+Tab (if on) |
| Focus panel / taskbar | Super+B | Super+B | — |
| Switch windows / same app | Alt+Tab / Alt+\` | Alt+Tab | Alt+Tab / Alt+\` |
| Close | Super+Q / Alt+F4 | Alt+F4 | Super+Q |
| Maximize / fullscreen | Super+↑ / Super+F | Super+↑ / F11 | Super+F |
| Snap / move focus | Super+←/→ | Super+←/→ | Super+H/J/K/L |
| Toggle tiling on workspace | Super+T | — | always tiling; Super+V floats |
| Workspace | Ctrl+1..9, Super+Ctrl+arrows, Super+scroll | Ctrl+Super+←/→ | Super+1..9 |
| Move window to workspace | Ctrl+Shift+1..9, Super+Ctrl+Shift+arrows | Ctrl+Super+Shift+←/→ | Super+Shift+1..9 |
| Terminal / Files | Ctrl+Alt+T / Super+E | same | Super+Return / Super+E |
| Settings | Super+, | Super+I | Super+, |
| Tasks | Ctrl+Shift+Esc | Ctrl+Shift+Esc | Ctrl+Shift+Esc |
| Quick panel / notifications | Super+C / Super+N | Super+A / Super+N | Super+C / Super+N |
| Lock | Super+L | Super+L | Super+L |
| Screenshot area / screen / window | Print / Shift+Print / Alt+Print | Super+Shift+S / Print / Alt+Print | as Lugh |
| Quarantine focused app (Phase 4+) | Super+Shift+Q | same | same |

## Security & privacy
- On lugh-compositor only the shell may bind toplevel management, screencopy, data control and output management ([compositor](compositor.md) §Protocols).
- Launcher history, notification history and screenshots stay local and can be cleared.

## Testing
- QML tests in `ui/shell/qml/tests/` against the mock `Services`; `make qml-check` loads every type and fails on warnings; visual checks with `make shots` (nested KWin).
- Core services: unit tests in `lugh-shell-core`, including a fake Hyprland socket and a private notifications bus.
- VM: open apps, launcher, 100 notifications, RSS stable; kill `lugh-shell` while locked → comes back locked.

## Open questions
- Desktop icons in Classic mode?
- Clipboard history: opt-in shell feature or left to apps?
