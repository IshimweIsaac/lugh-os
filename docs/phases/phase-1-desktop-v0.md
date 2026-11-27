# Phase 1 — Desktop v0

> Status: **In progress** (live desktop works in a VM; installer and Welcome not started) · Size: **L** · Depends on: Phase 0 · Specs: [shell](../specs/shell.md), [shell-bridge](../specs/shell-bridge.md), [installer](../specs/installer.md), [system-base](../specs/system-base.md) · Decisions: ADR-004, 006, 008, 009, 010, 012, 013, 014, 015, 020, 021, 024, 026, 027, 028, 029 · Status note: [releases/phase-1](../releases/phase-1.md)

## Goal

The ISO boots to a Lugh sign-in screen and into the Lugh desktop in Lugh mode on Hyprland: top bar islands, dock, launcher, notifications, control center, OSDs and lock screen, light theme by default. From the live session the user installs Lugh to disk with Calamares (Express or Advanced, one of four profiles) onto Btrfs with snapshots, and a short Welcome app greets them on first login.

## Scope

**In:** Hyprland as interim compositor (ADR-012, ADR-026); session plumbing; the LughUI component library; `lugh-shell` in Lugh mode only; app launching in systemd scopes (ADR-015); `lugh-greeter` on greetd (ADR-014); Calamares with profiles, Btrfs + snapper and LUKS; `lugh-welcome`; base apps per profile (ADR-024).

**Out:** Classic and Focus modes (Phase 2 best effort, Phase 5 complete); Settings app (Phase 2); Store and Lughfile restore (Phase 3); unattended install (Phase 6); quarantine borders (Phase 4/5).

## Deliverables

| Deliverable | Path | Package |
|---|---|---|
| Hyprland config (Lua) | `ui/shell/hypr/` | `lugh-session` |
| Session files, user units | `ui/shell/session/` | `lugh-session` |
| LughUI (`Lugh.UI` QML module) + gallery | `ui/components/` | `lugh-ui` |
| Shell | `ui/shell/`, `crates/lugh-shell-core/` | `lugh-shell` |
| Greeter | `ui/greeter/`, `crates/lugh-greetd/` | `lugh-greeter` |
| Calamares config, branding, profile module | `installer/` | `lugh-calamares-config` |
| Welcome app | `ui/welcome/` | `lugh-welcome` |
| Profile metapackages | `packaging/` | `lugh-desktop-{minimal,standard,gaming,developer}` |

## Work

Done items are marked ✓; see the [status note](../releases/phase-1.md) for evidence.

1. ✓ **Hyprland** 0.55 from trixie-backports, Lua config, portals `hyprland` + `gtk` (ADR-020, ADR-026). Details: [dev/hyprland.md](../dev/hyprland.md).
2. ✓ **Session:** `lugh.desktop` → `lugh-session` imports the environment into systemd and starts `lugh-session.target`; `lugh-shell.service` restarts on failure.
3. ✓ **LughUI:** `Theme` singleton with all DESIGN-SYSTEM tokens and reduce-motion; components with hover, pressed, focus, selected, disabled, loading, empty and error states; gallery for screenshot and contrast checks.
4. **Shell (Lugh mode):**
   - ✓ top bar islands, dock (pinned + running), launcher (Super+Space: apps, calculator, files), notifications (`org.freedesktop.Notifications`, toasts, history, DND), control center (Wi-Fi, Bluetooth, audio, brightness, power profiles, battery, dark mode), OSDs, wallpaper, workspaces through the Hyprland adapter in `lugh-shell-core::wm`.
   - ✓ keybinds reach the shell over D-Bus (`space.lugh.Shell1`).
   - ✓ apps start in `app-lugh-<appid>-<rand>.scope` units.
   - ✓ lock screen: shell overlay with PAM, state survives a shell crash (ADR-029).
   - open: polkit agent, tray (StatusNotifierItem host), idle auto-lock and lock on suspend, `ext-session-lock-v1`.
5. ✓ **Greeter:** greetd runs `lugh-greeter` in cage; user list, password, session picker, power actions; greetd IPC in Rust. Open: `tuigreet` fallback after repeated failures; hide Hyprland's own session entries.
6. **Installer (ADR-008):** not started. Calamares sequence with `packagechooser` for profiles; Express (erase or alongside, Btrfs, swap file) and Advanced (manual partitioning, ext4/Btrfs, LUKS); Btrfs subvolumes from [btrfs-layout.md](../dev/btrfs-layout.md) with snapper timeline and apt hooks; offline install for Minimal and Standard from an on-ISO pool; signed shim + GRUB with the Lugh theme (copied to `/boot` for encrypted roots); "Install Lugh" in the live dock.
7. **Profiles:** ✓ `lugh-desktop-minimal` (shell, greeter, Files, foot, Firefox, VLC). Open: Standard (+ image/PDF viewers, archiver, editor, calculator, printing, Flatpak; no office suite, ADR-013), Gaming (+ Steam with i386 multiarch, gamemode, mangohud), Developer (+ git, build-essential, podman, distrobox, VSCodium placeholder). Exact lists: [system-base](../specs/system-base.md).
8. **Welcome:** not started. Runs once per user; Appearance (light default, dark, accent) → Desktop mode (Lugh only) → office suite offer → Done; every page skippable; writes `~/.config/lugh/desktop.toml`.

## Acceptance criteria

1. The ISO boots (UEFI, UEFI+SB, BIOS) to the greeter; the live session autologins to the desktop.
2. Every shell surface works by keyboard alone and by mouse.
3. `notify-send` shows a toast that lands in history and respects DND.
4. Wi-Fi with a password, Bluetooth pairing, volume, output switching, brightness and power profiles work on a real laptop.
5. Every launched app is its own `app-lugh-*` scope.
6. `pkexec true` shows the Lugh polkit dialog.
7. Calamares installs each profile in QEMU (UEFI and BIOS), Minimal and Standard offline; the installed system boots to the greeter.
8. The installed system uses the Btrfs subvolumes; `snapper list` shows pre/post snapshots after `apt install hello`.
9. Advanced mode: manual partitioning and LUKS install and boot.
10. Minimal has no office suite, Store or games; Firefox and VLC are present.
11. Welcome runs on first login; theme and accent apply live.
12. All shell surfaces pass WCAG AA in light and dark (`scripts/check-contrast.py`), with a visible focus ring.
13. Killing `lugh-shell` restarts it in under 1 s; open apps are unaffected.

## Testing

- `make test-boot` (3 firmware modes) and `make test-desktop` (VM walkthrough with screenshots; [testing-desktop.md](../dev/testing-desktop.md)).
- QEMU install tests per profile × {UEFI, BIOS} once Calamares exists.
- `cargo test` for `lugh-shell-core` and `lugh-greetd`; LughUI gallery screenshots and contrast check.
- Manual: Intel, AMD and NVIDIA hardware; HiDPI and fractional scaling; suspend/resume; keyboard-only walkthrough; Orca.

## Performance budget

| Metric | Budget |
|---|---|
| Session RAM after login, Minimal, no apps | ≤ 600 MB |
| `lugh-shell` RSS idle | ≤ 150 MB |
| Launcher open → first frame / results | ≤ 80 ms / ≤ 50 ms |
| Shell animations on an Intel UHD 620 class iGPU | 0 dropped frames at 60 Hz |
| Boot to greeter (installed, NVMe) | ≤ 15 s |
| Login → desktop usable | ≤ 2 s |
| ISO size (with offline pool) | ≤ 2.5 GB |

## Risks

| Risk | Mitigation |
|---|---|
| Blur and glass too costly on weak GPUs | blur on shell surfaces only; automatic low-power mode on software rendering |
| Lock screen and PAM are security-sensitive | minimal PAM path; `ext-session-lock-v1` and a security review before the Phase 7 beta |
| Calamares profiles and offline pool | network install for Gaming and Developer first; CI install tests per profile |
| Phase too large | Lugh mode only; existing apps for files, terminal and editor |

## Exit checklist

Global definition of done ([ROADMAP](../ROADMAP.md)), plus: `space.lugh.Shell1` documented with CLI equivalents; [shell](../specs/shell.md) and [installer](../specs/installer.md) specs updated with final choices; [releases/phase-1](../releases/phase-1.md) rewritten as the release note with known limitations.
