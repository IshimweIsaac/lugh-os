# lugh-compositor — Spec

> Status: **Draft** · Owner phase: **5** (R&D may start after Phase 1) · Related ADRs: ADR-004, ADR-005, ADR-012, ADR-015, ADR-017, ADR-020

## Purpose

The Rust/Smithay Wayland compositor that replaces Hyprland in Phase 5 (ADR-005, ADR-012). It owns the screen, input, window layout, animations and the security boundary between apps. It must feel faster and smoother than Hyprland, support floating (Lugh, Classic) and tiling (Focus) modes, and enforce Shield's window isolation. Not started; nothing in the repo implements it yet.

## Requirements

### Functional
- **FR-1** Backends: DRM/KMS (libseat/logind) on hardware, nested (winit) for development, headless for CI.
- **FR-2** Floating and tiling policies per workspace, with mode presets (§Layout policies).
- **FR-3** Server-side decorations via `xdg-decoration` (buttons left or right per mode); CSD clients still work.
- **FR-4** Implements §Protocols, including `lugh-shell-v1`.
- **FR-5** Restricted protocols only for privileged clients; sandboxed clients (`wp-security-context-v1`) get the reduced set in §Shield enforcement.
- **FR-6** Direct scanout for fullscreen surfaces; overlay/cursor planes where possible.
- **FR-7** VRR per output (off / fullscreen-only default / always); `tearing-control` for games that opt in.
- **FR-8** Multi-monitor hotplug, fractional scale, refresh rate, rotation, mirroring.
- **FR-9** libinput (pointer, touchpad, touch, tablet), xkbcommon, 1:1 gestures, bindings from `desktop.toml`.
- **FR-10** Xwayland, with HiDPI options.
- **FR-11** IPC socket and `lugh wm` CLI.
- **FR-12** Greeter mode (`--greeter`): one fullscreen client, no shell.

### Non-functional
| ID | Target |
|---|---|
| NFR-1 | p99 frame time ≤ refresh interval during all animations at 60/120/144 Hz on Intel Xe / AMD RDNA2 iGPUs |
| NFR-2 | Input-to-present latency no worse than Hyprland or KWin on the same machine |
| NFR-3 | Idle CPU ≈ 0% (no repaint without damage); idle RSS ≤ 80 MB with 10 windows |
| NFR-4 | Direct scanout for every fullscreen game with compatible buffers |
| NFR-5 | Fuzzed config and protocol parsing, no `unwrap()` on client input, panic = abort with coredump |
| NFR-6 | Reduce-motion honored, AT-SPI keyboard grabs for Orca, screen zoom (Phase 5.x) |

## Design

### Structure
A future `crates/lugh-compositor` crate with modules for: backends (udev/DRM+GBM+EGL with multi-GPU, winit, headless), rendering, frame scheduling, window management (workspaces, floating, tiling, decorations, mode policy), animations, input (bindings, gestures), protocols (`lugh-shell-v1`, restricted-global gating), client security classes, Xwayland, IPC and config.

### Rendering and frame scheduling
- Smithay `GlesRenderer`, Pixman fallback for VMs without GPU acceleration. Vulkan is research, not committed.
- Per-output damage tracking; nothing renders without damage or a running animation.
- Late-latching scheduler: predict render time (EWMA of GPU timings + margin) and start compositing at `next_vblank − predicted − margin`.
- Animations are evaluated at the predicted presentation time; `presentation-time` feedback goes to clients.
- `DrmCompositor` assigns planes; `linux-dmabuf` v4 feedback tells clients which formats allow scanout.
- Explicit sync (`linux-drm-syncobj-v1`), required for NVIDIA proprietary (≥ 560 assumed).
- HDR (`wp-color-management-v1`) is a post-Phase-5 stretch goal, not promised for 1.0.
- Hybrid GPUs: render on the GPU driving each output; apps get the iGPU unless `DRI_PRIME` or a per-app setting says otherwise.

### Input
- Gestures: 3-finger horizontal = workspace, 4-finger up or pinch = overview. Gestures drive animations 1:1; release settles with a spring at the finger's velocity.
- Bindings compiled from `[bindings.<mode>]` + `[bindings.user]`. `wm.*` is handled internally, `shell.*` goes to the shell over `lugh_shell_manager_v1` (no D-Bus on the hot path), `exec` spawns in a systemd scope (ADR-015).
- `keyboard-shortcuts-inhibit` honored for games, VMs and remote desktops; Super+Esc can't be inhibited.
- Pointer constraints + relative pointer for games; `text-input-v3` / `input-method-v2` for IME.

### Layout policies
| | Lugh | Classic | Focus |
|---|---|---|---|
| Default layout | floating | floating | tiling (dwindle) |
| Tiling | per workspace (Super+T) | snap only | always (per-window float) |
| Snapping | edges + quarters | edges + snap layouts on maximize-hover | n/a |
| Decorations | SSD, buttons left, 14 px radius | SSD, buttons right, 8 px radius | 2 px accent border only |
| Gaps | 8 px when tiled | n/a | inner 6 / outer 10 |
| Animations | full (spring open/close, genie minimize) | standard (scale/fade) | snappy (short slides) |

Floating geometry is stored per window, so Focus → Lugh restores positions.

### Animations
Springs and cubic-bezier with durations from [DESIGN-SYSTEM](../DESIGN-SYSTEM.md) §5. Close and resize are snapshot-based (the last buffer outlives the client; resize cross-fades). Every animation is interruptible with velocity preserved. `reduce_motion` turns transforms into 100 ms fades.

### Protocols
| Protocol | Access |
|---|---|
| core (`wl_*`), `xdg-shell`, `xdg-decoration`, `xdg-activation-v1`, `xdg-foreign-v2`, `xdg-output`, `xdg-toplevel-icon-v1`, `xdg-dialog-v1` | all (activation limited for sandboxed) |
| `linux-dmabuf-v1`, `linux-drm-syncobj-v1`, `presentation-time`, `viewporter`, `fractional-scale-v1`, `single-pixel-buffer-v1`, `alpha-modifier-v1`, `content-type-v1`, `tearing-control-v1` | all |
| `cursor-shape-v1`, pointer constraints/relative/gestures, `tablet-v2`, `text-input-v3`, `primary-selection-v1` | all (no primary selection for sandboxed) |
| `idle-inhibit-v1`, `keyboard-shortcuts-inhibit-v1` | normal + privileged |
| `ext-idle-notify-v1`, `ext-session-lock-v1`, `wlr-layer-shell-v1` | privileged (normal clients may use layer-shell `bottom`/`background` only) |
| `ext-foreign-toplevel-list-v1`, `wlr-foreign-toplevel-management-v1`, `ext-workspace-v1` | privileged |
| `ext-image-copy-capture-v1`, `ext-image-capture-source-v1`, `wlr-screencopy-v1` | privileged (portal, shell) |
| `ext-data-control-v1` / `wlr-data-control-v1` | privileged (approved clipboard managers) |
| `wlr-output-management-v1`, `wlr-gamma-control-v1` | privileged (settings, night light) |
| `input-method-v2`, `virtual-keyboard-v1` | privileged (registered IME / on-screen keyboard) |
| `wp-security-context-v1` | privileged (Shield, Flatpak) |
| `lugh-shell-v1` | shell only |

**Client classes.** Normal apps use the public socket. The shell, portal backend, settings daemon and greeter are spawned by the compositor on a pre-connected privileged socket (`WAYLAND_SOCKET`); the list is in root-owned `/usr/share/lugh/compositor/privileged.toml`. Sandboxed clients arrive through security-context sockets.

### `lugh-shell-v1` (draft; XML to live in `protocols/`)
- `lugh_shell_manager_v1` (privileged global). Requests: `set_mode(mode)`, `action(name, arg)` for `wm.*`, `get_window(ext_foreign_toplevel_handle, new lugh_window_v1)`, `show_snap_zones(output, layout_set)`, `set_reduce_motion(enabled)`. Events: `mode_changed`, `shell_action(name, arg)` (bindings for `shell.*`), `gesture(kind, phase, progress, velocity)`, `overview_state(open)`.
- `lugh_window_v1`. Requests: `set_minimize_rect(surface, x, y, w, h)`, `request_attention()`. Events: `marks(quarantined, shield_profile, bridge_bottle, verified_app_id)`, `workspace`, `closed`.
- Standard Wayland versioning (additive within a version).

### Shield enforcement (ADR-017)
Clients on a security-context socket with `sandbox_engine = "space.lugh.shield"` (or `org.flatpak`):
- restricted globals are not advertised;
- clipboard read only on an explicit user paste into the focused window (per-session "Allow clipboard" in Shield); copy-out allowed and tagged with a toast;
- `xdg-activation` focus stealing ignored unless user-initiated in that window;
- no global shortcuts or shortcut inhibit; no self-capture (others may screenshot it);
- marked with a 3 px diagonal-striped `danger` border, a shield badge and a title prefix (never color alone). Flatpak apps get no quarantine marking.

### Portals (`xdg-desktop-portal-lugh`)
Rust daemon: `Screenshot`, `ScreenCast` (PipeWire from `ext-image-copy-capture`, QML picker), `GlobalShortcuts` (after user approval), `Settings` (`color-scheme`, `accent-color`, `contrast`), `Access`, `Inhibit`, `Background`. `FileChooser` is delegated to `xdg-desktop-portal-gtk`. `lugh-portals.conf` routes to `lugh`, then `gtk`.

### Xwayland
Started on demand. HiDPI default "scaled", with a per-app native override (`[xwayland] force_zero_scaling`). Fullscreen Xwayland games are eligible for direct scanout; this path matters for [Bridge](bridge.md) (Wine/Proton).

### Configuration and IPC
- Sections `[compositor]` (`vrr`, `allow_tearing`, `debug_overlay`), `[outputs."<name>"]` (`mode`, `scale`, `position`, `vrr`), `[xwayland]`, `[input]` and `[bindings.*]` in `desktop.toml`. Reloaded live (debounced 200 ms); invalid config keeps the last good one and notifies with the key at fault.
- `$XDG_RUNTIME_DIR/lugh/compositor.sock`, JSON lines, same UID only (`SO_PEERCRED`). `lugh wm windows|workspaces|focus|workspace|mode|outputs|reload|stats|events|debug damage`.

### Robustness
A compositor crash ends the session: panic = abort + coredump, fuzzing, and a **safe session** at the greeter (software rendering, default config) after two crashes in 10 minutes. Qt apps set `QT_WAYLAND_RECONNECT=1`; full session survival is research.

## UX
Window behaviour, animations, snap-zone overlay, quarantine marking, and a debug overlay (Super+Shift+F12 or `debug_overlay = true`) with frame-time graph, scanout, VRR and damage. Config errors appear as notifications; a GPU reset shows "Display reset" and recovers without logout where the driver allows. Default bindings: [shell](shell.md) §Default shortcuts.

## Security & privacy
- Screencopy, toplevel management, data control and virtual input are not exposed to ordinary clients.
- IPC is same-UID only; no network listeners. Window titles are not logged at the default level.

## Testing
- Property tests for layouts (no overlap, gaps respected), spring math; `cargo fuzz` on config.
- WLCS where applicable, plus gating tests (normal clients can't see screencopy; sandboxed clients can't read the clipboard).
- Headless perf scenes in CI ([build-and-release](build-and-release.md)): p99 ≤ 6.9 ms, regressions > 10% fail.
- Latency (evdev → presentation timestamp) against Hyprland and KWin on the Phase 7 hardware lab; hardware matrix across Intel, AMD, NVIDIA (proprietary and NVK), hybrid and mixed-DPI setups; Proton games for scanout and VRR.

## Open questions
- Vulkan renderer: Phase 5 spike or after 1.0?
- Minimum NVIDIA driver (≥ 560 proposed).
- Own QML file chooser portal vs `xdg-desktop-portal-gtk`.
- Screen zoom in Phase 5 or 5.x?
- Layer-shell `top`/`overlay` for normal clients (third-party bars)?
