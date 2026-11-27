# Lugh: Decision Log

Each significant decision is a short ADR. To change one, add a new ADR that supersedes it; don't rewrite history. Status: **Accepted**, **Proposed** or **Superseded by ADR-NNN**.

## ADR-001: Debian 13 "trixie" as the base
**Accepted**, 2026-11-08. Lugh builds on Debian 13 stable (`main contrib non-free non-free-firmware`), `trixie-backports` and our own apt repo. We don't maintain a kernel or a distribution; components too old for desktop or gaming use (Mesa, kernel, Wine, Hyprland) come newer from the Lugh repo (ADR-003).

## ADR-002: live-build for the ISO
**Accepted**, 2026-11-08. The ISO is built with Debian's `live-build` from `iso/`, in CI. Rejected: mmdebstrap + scripts (more upkeep), a debian-cd fork (too heavy).

## ADR-003: Our own apt repository
**Accepted**, 2026-11-08. Every Lugh component ships as a `.deb` from a signed Lugh repo (aptly), which also carries selected newer upstream packages. Updates flow through apt; we must sign, host and maintain it. Hosting is open (VISION, open questions).

## ADR-004: Wayland only
**Accepted**, 2026-11-08. No X11 session; X11 apps use Xwayland. Simpler, more secure (Shield needs it) and better frame pacing. Some X11-only tools (global hotkeys, some recorders) won't fully work.

## ADR-005: Compositor in Rust on Smithay
**Accepted**, 2026-11-08. `lugh-compositor` uses Rust and Smithay, as COSMIC and niri do. Rejected: C on wlroots (memory-unsafe, API churn), forking a compositor (inherits its design). It is large work, so it lands in Phase 5 (ADR-012).

## ADR-006: Qt 6 / QML for all UI
**Accepted**, 2026-11-08. Shell, apps, greeter and installer branding use Qt 6 + QML, with Rust logic bridged by **cxx-qt**. GPU-rendered, one visual language, and Calamares already uses Qt.

## ADR-007: Rust daemons over D-Bus
**Accepted**, 2026-11-08. Each feature has a Rust daemon with a versioned D-Bus API (`zbus`); UIs are thin clients; privileged calls go through **polkit**. The CLI and Lughfile script the same APIs.

## ADR-008: Calamares as the installer
**Accepted**, 2026-11-08. Calamares with Lugh branding, custom QML pages and a profile module. Unattended mode (for Windows Setup) is driven by a preset file.

## ADR-009: Btrfs + snapshots by default
**Accepted**, 2026-11-08. Btrfs with subvolumes `@`, `@home`, `@var_log`, `@cache`, `@snapshots`; `snapper` snapshots around every apt transaction; `grub-btrfs` makes them bootable. ext4 in Advanced. Retention limits cap disk use. Layout: [dev/btrfs-layout.md](dev/btrfs-layout.md).

## ADR-010: Light theme by default
**Accepted**, 2026-11-08. Dark is one click away; automatic switching is optional.

## ADR-011: Firefox as the default browser
**Accepted**, 2026-11-08. Current Firefox (not ESR) from Mozilla's APT repo, with Mozilla's defaults. The base image adds Mozilla's repo and key.

## ADR-012: Shell on Hyprland first, own compositor later
**Accepted**, 2026-11-08. Phases 1–4 run `lugh-shell` on Hyprland. The shell uses standard Wayland protocols plus a thin Hyprland IPC adapter, so it survives the switch to `lugh-compositor` in Phase 5. Quarantine borders and mode-specific animation are limited until then.

## ADR-013: No office suite shipped
**Accepted**, 2026-11-08. No profile ships one; LibreOffice and OnlyOffice are featured in the Store and the welcome app.

## ADR-014: greetd + our own QML greeter
**Accepted**, 2026-11-08. `greetd` with `lugh-greeter`. Rejected: SDDM (heavier, X11 legacy), GDM (tied to GNOME).

## ADR-015: Every app in its own systemd scope
**Accepted**, 2026-11-08. Apps start as transient user scopes (`app-lugh-<appid>-<rand>.scope`). This gives exact per-app grouping in Tasks, resource limits, and freeze/network-cut for Shield.

## ADR-016: One Wine bottle per app; umu for gaming
**Accepted**, 2026-11-08. Bridge gives each app or launcher its own prefix. Gaming bottles run Proton through umu-launcher; app bottles use WineHQ builds from the Lugh repo. Runners and runtimes are shared to save disk.

## ADR-017: Sandboxing with bubblewrap + Landlock + seccomp
**Accepted**, 2026-11-08. Shield combines bubblewrap, Landlock, seccomp, overlayfs (throwaway writes), `pasta` (filtered network), cgroups and nftables. Unprivileged, no setuid of our own. Window isolation (clipboard, screenshots) needs our compositor (Phase 5).

## ADR-018: Lughfile is TOML in a git repo
**Accepted**, 2026-11-08. `~/.config/lugh/lugh.toml` plus `dotfiles/` and `bridge/`, versioned with git, read and written by the `lugh` CLI and Settings. Declarative-ish, not bit-for-bit reproducible. Never holds secrets.

## ADR-019: Store backends: PackageKit + libflatpak + Bridge
**Accepted**, 2026-11-08. `lugh-stored` uses PackageKit (apt), libflatpak (Flathub) and Bridge recipes, with AppStream metadata. We don't reimplement apt.

## ADR-020: Desktop plumbing
**Accepted**, 2026-11-08. PipeWire + WirePlumber, NetworkManager, BlueZ, power-profiles-daemon, UPower, fwupd, xdg-desktop-portal (`-hyprland` + `-gtk` until `xdg-desktop-portal-lugh` in Phase 5), gnome-keyring, and the shell's own polkit agent.

## ADR-021: Inter and JetBrains Mono
**Accepted**, 2026-11-08. UI font Inter, monospace JetBrains Mono, Noto as fallback (scripts and emoji).

## ADR-022: License
**Proposed.** GPL-3.0-or-later for Lugh apps and daemons (matches Calamares and Qt's GPL; Smithay's MIT is compatible). Awaiting the founder's confirmation.

## ADR-023: firewalld, default-deny inbound
**Accepted**, 2026-11-08. Zone `lugh-public` denies inbound except DHCPv6 client and mDNS; a "Home" profile in Settings opens LAN sharing. Rejected ufw: no D-Bus API, no per-connection zones. Details: [specs/system-base.md](specs/system-base.md).

## ADR-024: Light Qt default apps (interim)
**Accepted**, 2026-11-08. Files `pcmanfm-qt`, terminal `foot`, images `qimgv`, PDF `qpdfview`, archives `lxqt-archiver`, text `featherpad`, calculator `qalculate-qt`: light and on our toolkit, without KDE Frameworks or GNOME. Open: a QML **Lugh Files** later, for better Shield and Bridge integration.

## ADR-025: Founder logo; logo amber separate from the UI accent
**Proposed**, 2026-11-09. The founder's mark (charcoal "L" `#2A2420`, amber sun `#EE9A2E`; light "L" `#EDEBE6` on dark) lives in `branding/logo/` with its own colors. The UI `accent` stays `#E8962E`, whose contrast pairs are measured. If the founder wants one amber, change it in one place and run `make brand-assets`.

## ADR-026: Hyprland from trixie-backports, configured in Lua
**Accepted**, 2026-11-10. The interim compositor is Hyprland 0.55.x from trixie-backports (trixie main has none), configured in **Lua** (`ui/shell/hypr/`), because hyprlang `.conf` is legacy in 0.55 and gone in 0.57. Per-mode generated config is Lua too, applied with `hyprctl reload config-only`. Socket2 events and `hyprctl -j` are unchanged, so the shell core's Hyprland adapter is unaffected. Rejected: pinning an old hyprlang release (dead end). Details: [dev/hyprland.md](dev/hyprland.md).

## ADR-027: One JSON bridge between QML and a Qt-free Rust core
**Accepted**, 2026-11-10. Shell services live in `lugh-shell-core` (plain Rust: zbus, tokio, no Qt) and reach QML through one small JSON protocol ([specs/shell-bridge.md](specs/shell-bridge.md)) behind a single cxx-qt object, instead of a QObject and list model per service. In development, `lugh-shell-devd` serves the same core over a WebSocket so the preview uses a real machine's services. Rejected: per-service cxx-qt objects (much glue and `unsafe`, untestable without Qt); a separate daemon in production (IPC on every keystroke). Services are unit-testable and scriptable; state must stay small.

## ADR-028: Lugh mode gets its own "Liquid" design language
**Accepted**, 2026-11-10 (founder direction: floaty, liquid, compact). Lugh mode drops the full-width top bar, opens panels by morphing out of what was touched, and goes icon-first with expandable detail. The full-width bar moves to a future Mac-like mode; a Windows-like mode follows. LughUI gains the matching tokens and components. The current layout (one bottom panel, since revised from top islands) is in [design/lugh-mode.md](design/lugh-mode.md), which overrides DESIGN-SYSTEM §8 for Lugh mode.

## ADR-029: Phase 1 lock screen is a shell overlay with PAM
**Accepted**, 2026-11-10. The lock screen is a shell QML overlay with exclusive keyboard on every output, authenticating through PAM. The locked state persists in `$XDG_RUNTIME_DIR/lugh/locked`, so a restarted shell (≈200 ms) comes back locked. `ext-session-lock-v1` waits because Qt has no client and a C++ QtWayland plugin could not be verified this phase. A shell crash exposes the desktop briefly; closing that gap is tracked for the pre-beta security review.
