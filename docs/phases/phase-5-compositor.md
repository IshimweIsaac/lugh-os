# Phase 5 — Own compositor (`lugh-compositor`)

> Status: **Draft** · Size: **XL** · Depends on: Phase 1 (shell), Phase 4 (Shield); R&D may start after Phase 1 · Specs: [compositor](../specs/compositor.md), [shell](../specs/shell.md), [shield](../specs/shield.md) · Decisions: ADR-004, 005, 012, 017, 020

## Goal

Replace Hyprland with `lugh-compositor` (Rust, Smithay; ADR-005). It runs Lugh, Classic and Focus modes and switches between them live in under 300 ms, enforces Shield window isolation with quarantine borders, ships `xdg-desktop-portal-lugh`, and meets the VISION §11 performance targets as release gates. Hyprland stays as a fallback session for one release.

## Scope

**In:** DRM/KMS (atomic), libinput, libseat; GLES renderer with damage tracking, vblank-aware scheduling, direct scanout and VRR; fractional scaling, multi-monitor with hotplug; Xwayland (`xwayland-satellite` or Smithay's, decided by spike); floating with snap layouts, dwindle and master-stack tiling per workspace; the three modes as layout policy + shell layout; the protocols in [ARCHITECTURE](../ARCHITECTURE.md) plus `lugh-shell-v1`; Shield enforcement through `wp-security-context-v1`; portal backend (Screenshot, ScreenCast, GlobalShortcuts, basic RemoteDesktop); spring animation engine; config file; nested and headless backends for development and CI.

**Out:** Vulkan renderer; HDR and colour management (after 1.0); tablet mode; a full RDP server.

## Deliverables

| Deliverable | Path | Package |
|---|---|---|
| Compositor | `crates/lugh-compositor/` | `lugh-compositor` |
| `lugh-shell-v1` protocol | `protocols/` | `lugh-protocols` (dev) |
| Portal backend + portals config | `crates/xdg-desktop-portal-lugh/` | `xdg-desktop-portal-lugh` |
| Session files, default config | `packaging/` | `lugh-session`, `lugh-compositor` |
| Shell backend for `lugh-shell-v1` | `crates/lugh-shell-core` (`wm` module) | `lugh-shell` |
| Perf harness | `tests/perf/` | CI only |

## Work

Architecture, protocol list and the `lugh-shell-v1` contract: [compositor spec](../specs/compositor.md).

1. **Spikes first:** Smithay skeleton on the nested backend; Spike A compares `xwayland-satellite` and Smithay Xwayland on Steam, Wine games, JetBrains, Electron, clipboard and DnD; Spike B measures GLES frame timing on Intel, AMD and NVIDIA. Outcomes become ADRs.
2. **Backend and outputs:** udev + libseat, atomic commits, cursor plane; hotplug restoring per-monitor-set layouts; per-output mode, fractional scale, transform, VRR (auto = fullscreen only); `wlr-output-management` for Settings; DPMS and idle protocols.
3. **Rendering:** per-output damage with buffer age; late render before vblank with presentation feedback; direct scanout and overlay planes; opt-in tearing for games; rounded corners, shadows and cached blur for shell surfaces.
4. **Input:** libinput with per-device settings from settingsd; keybinding engine with per-mode defaults; 3- and 4-finger swipes; pointer constraints, relative pointer, shortcut inhibit; `text-input-v3` and `input-method-v2`.
5. **Window management:** xdg-shell with server-side decorations in Lugh and Classic; `ext-workspace-v1`; snap zones and snap layouts; tiling with gaps and per-window float; window rules; overview and Alt+Tab.
6. **Modes:** a mode bundles layout defaults, decoration side, keymap, animation profile and shell layout. `lugh-shell-v1` carries `set_mode`, `mode_changed`, window marks and animation hints; compositor and shell switch in one animated transaction. Mode is persisted in `desktop.toml` (owned by settingsd).
7. **Animations:** retargetable springs (DESIGN-SYSTEM motion tokens); reduce motion turns every animation into a 100 ms cross-fade; animations never block input or commits.
8. **Shield:** shieldd creates a tagged security-context socket per quarantined session; tagged clients are denied screencopy, data-control, global shortcuts, foreign-toplevel listing, virtual input, input-method and layer-shell; clipboard only on explicit focused paste; striped danger border plus a shield icon. The Phase 4 `cage` workaround is retired.
9. **Portals:** Screenshot with a shell-drawn picker, ScreenCast over PipeWire DMA-BUF, GlobalShortcuts, basic RemoteDesktop with consent; FileChooser stays with the GTK portal.
10. **Config:** `~/.config/lugh/compositor.toml`, hot-reloaded with validation errors as notifications; Settings writes the same file.
11. **Migration:** the shell's `wm` module gains a `lugh-shell-v1` backend next to Hyprland, chosen at runtime; parity checklist (workspaces, toplevels, lock, OSDs, notifications, launcher, polkit); greetd lists **Lugh** and **Lugh (Hyprland fallback)** for one release.
12. **Perf gates:** headless replay scenarios (20 windows, drag-resize, workspace swipes, mode switch, video, blur-heavy launcher) produce frame-time histograms; input-to-photon measured on real hardware against Hyprland and KWin; CI fails on a > 5 % regression.

## Acceptance criteria

1. Lugh boots into `lugh-compositor` by default; the Hyprland fallback is still listed.
2. Lugh → Classic → Focus → Lugh with 10 windows takes < 300 ms per switch with no lost windows.
3. Fullscreen games use direct scanout with VRR active on a VRR monitor.
4. 125 % and 150 % scaling render crisp text in Qt, GTK4 and Firefox; Xwayland apps are usable.
5. Dock/undock restores the per-monitor layout within 2 s.
6. A quarantined app can't screenshot, read the clipboard in the background, register global shortcuts or list windows, and shows a striped border with a shield icon.
7. Screen sharing works in Firefox (WebRTC) and OBS.
8. Native Steam, a DXVK game through Bridge, a JetBrains IDE, an Electron app and LibreOffice work.
9. Reduce motion replaces movement with cross-fades.
10. All gates below pass on the reference hardware.

## Testing

- Headless perf scenarios on every change to `crates/lugh-compositor`; protocol conformance and Shield denial clients; nested smoke test and QEMU boot with virtio-gpu.
- Unit: property tests for layouts (no overlaps, nothing off-screen), spring solver, config validation, per-mode keybinds.
- Manual per reference machine: Intel laptop, AMD desktop, NVIDIA desktop, hybrid laptop; 60 and 144 Hz+, VRR, 4K at 150 %, two and three monitors; suspend and lid close; IME; keyboard-only and screen reader.

## Performance gates (VISION §11)

| Metric | Gate |
|---|---|
| Dropped frames in animation scenarios | 0 at 60/120/144 Hz on an Iris Xe class iGPU |
| Compositing frame time p99 | < 50 % of the refresh interval |
| Input-to-photon | ≤ Hyprland and ≤ KWin, same machine |
| Mode switch | < 300 ms end to end |
| Compositor idle RSS | ≤ 80 MB (one 4K output) |
| Idle session RAM | Minimal ≤ 450 MB, Standard ≤ 750 MB |
| Fullscreen game | direct scanout, pacing within 2 % of bare KMS |
| Idle CPU, static desktop | ≈ 0 % (no redraw without damage) |

## Risks

| Risk | Mitigation |
|---|---|
| Compositors take years | R&D from Phase 1; reuse Smithay and niri/COSMIC patterns; Hyprland fallback; Vulkan and HDR cut |
| NVIDIA quirks (GBM, explicit sync, VRR) | `linux-drm-syncobj-v1` from day one; NVIDIA on the reference matrix |
| Xwayland edge cases | Spike A early; real-app regression list in CI |
| Smithay API churn | pin versions, upgrade deliberately, upstream fixes |
| Blur costs frame time on iGPUs | cached, reduced-resolution blur; auto-off on low-end GPUs |
| Mode-switch glitches | one transaction across compositor and shell; tested in headless replay |

## Exit checklist

Global definition of done ([ROADMAP](../ROADMAP.md)), plus: perf gates enforced in CI and an input-latency report published; spike ADRs recorded; Hyprland fallback shipped as deprecated with a removal release named; `lugh-shell-v1` and the portal documented, with `lugh desktop mode <name>`; `docs/releases/phase-5.md` written.
