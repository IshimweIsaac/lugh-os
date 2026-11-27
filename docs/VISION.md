# Lugh OS: Vision

> Status: **Approved v0.2**, 2026-11-08. What Lugh is. Decisions and their reasons are in [DECISIONS.md](DECISIONS.md), build order in [ROADMAP.md](ROADMAP.md), how it fits together in [ARCHITECTURE.md](ARCHITECTURE.md).

## 1. What Lugh is

A Debian-based desktop OS that is:

- **Easy for people coming from Windows.** Installing it, installing apps and running Windows software feel familiar.
- **Respected by Linux people.** Fast, keyboard-friendly, declarative, hackable.
- **Optional by default.** Every big feature can be switched off. A minimal install is *desktop + browser + VLC*.

Lugh is the Irish god of light and of crafts: the brand is warm, bright and well-made.

## 2. Principles

1. **Fast and fluid first.** Animations hold the display's refresh rate; every feature is measured (§11).
2. **Light by default.** Nothing heavy runs unless asked for.
3. **One click for the common case, full control in Advanced.**
4. **Everything is optional.** Profiles decide what ships.
5. **Your setup is a file.** System state can be exported, versioned and restored.
6. **Safe to try things.** Untrusted apps and folders open in quarantine with one click.

## 3. Base system

Debian 13 "trixie" with backports and a Lugh apt repo for our packages and a newer kernel and Mesa (ADR-001, 003). x86_64 first. `non-free-firmware` included. Wayland only (ADR-004). UEFI + Secure Boot through Debian's signed boot chain; legacy BIOS in Advanced. Btrfs with automatic snapshots by default, ext4 in Advanced (ADR-009). ISO built with live-build in CI (ADR-002).

## 4. Desktop

Lugh's own shell, with three **modes** the user switches live in Settings, without logging out:

| Mode | Look | For |
|---|---|---|
| **Lugh** (default) | Lugh's "Liquid" design: one floating glass panel, panels that grow out of what you touched, compact and icon-first ([design/lugh-mode.md](design/lugh-mode.md)) | Everyone |
| **Classic** | Windows-like: bottom taskbar, Start menu, buttons on the right, Alt+Tab, snap layouts | People coming from Windows |
| **Focus** | Minimal tiling with gaps, keyboard-driven | Power users |

Parts: `lugh-compositor` (floating and tiling, VRR, direct scanout, fractional scaling; Hyprland until Phase 5), `lugh-shell` (panel, launcher, notifications, quick panel, lock screen, overview), `lugh-settings`, and `lugh-greeter`. Light theme by default, changeable accent, Inter and JetBrains Mono, short spring motion with a "reduce motion" switch: see [DESIGN-SYSTEM.md](DESIGN-SYSTEM.md).

## 5. Installer

**From Windows: `LughSetup.exe`.** Click **Install Lugh**: it checks the PC (UEFI, disk space, BitLocker, Fast Startup, Secure Boot), shrinks Windows for dual boot (or replaces it), adds a boot entry and reboots into an **unattended** install. It suspends BitLocker after confirming the user has the recovery key, turns off Fast Startup and hibernation, and refuses rather than risk data on low space or odd layouts. **Advanced** offers manual partitioning or writing a USB.

**From ISO/USB:** Calamares, branded (ADR-008). Express is a handful of screens; Advanced adds manual partitioning, LUKS and the filesystem choice. The installer can also **restore from a Lughfile** git URL (§7).

**Profiles**, picked at install and changeable later:

| Profile | Ships with |
|---|---|
| **Minimal** | Desktop, Firefox, VLC |
| **Standard** | + image viewer, PDF reader, archive manager, Store, Bridge. No office suite (ADR-013) |
| **Gaming** | + Steam, GameMode, MangoHud, gaming Wine profiles, controller support |
| **Developer** | + an IDE, git, Docker/Podman, selectable toolchains, terminal extras |

## 6. Lugh Store

One store over apt, Flathub and **Windows apps** through Bridge recipes; the best source is chosen automatically and can be overridden (ADR-019). **Windows-aware search:** "Photoshop" shows the native version if any, good alternatives, or "Run the Windows version" through a tested recipe. Double-clicking an `.exe` or `.msi` opens Bridge. System, app and firmware (fwupd) updates in one place, each preceded by a snapshot.

## 7. Lughfile: your setup as code

A git repo at `~/.config/lugh/` (ADR-018): `lugh.toml` (packages, flatpaks, Windows apps, services, mode, theme), `dotfiles/`, and Bridge bottles. `lugh export`, `lugh apply`, `lugh diff` and `lugh sync`, each also in Settings. It is *declarative-ish*, not bit-for-bit reproducible like Nix: it reliably restores packages, settings, dotfiles and services.

## 8. Shield (quarantine)

- **Open in Quarantine** (right-click any app, file, `.exe` or folder): no home access, no network by default, and writes go to a throwaway layer you review, keep or discard.
- **Quarantine a folder:** everything inside opens sandboxed (downloads, USB sticks, cloned repos).
- **Quarantine a running process:** freeze it, cut its network, limit CPU and memory, or kill it. Full isolation needs a relaunch in quarantine, which is offered.
- **Auto-quarantine downloads** (optional), like Mark of the Web.

Quarantined windows get a striped border and a shield icon (never color alone) and are blocked from screenshots, clipboard and global hotkeys. Built on ADR-017, with window isolation enforced by our compositor.

## 9. Lugh Bridge: Windows apps and games

One isolated Wine bottle per app (ADR-016), pre-tuned by profile (*Gaming*: Proton via umu, DXVK, VKD3D-Proton; *Apps*: stable Wine, fonts, .NET, VC++; *Legacy*; *Custom*). Versioned community **recipes** install popular apps and launchers (Epic, GOG, EA, Ubisoft, Battle.net) with the right fixes. Native Steam with Proton; all games in one library. Menu entries, file associations, tray icons, per-bottle backup in the Lughfile, and any bottle can run in quarantine.

## 10. Lugh Tasks

Task manager and service manager in one:

- Apps and processes grouped exactly by systemd scope (ADR-015), with CPU, RAM, GPU, disk, network and energy per process; live performance graphs.
- Every systemd unit: start, stop, enable, disable, mask; **edit unit files** as validated drop-ins with one-click revert; per-unit journald logs; timers, sockets, failed units, dependencies.
- Startup apps and boot analysis. Quarantine, freeze, priority and limits for any process. Privileged actions through polkit.

## 11. Performance targets

Verified in CI where possible.

| Metric | Target |
|---|---|
| Animations | No dropped frames at 60, 120 and 144 Hz on mid-range iGPUs |
| Input to photon | No slower than Hyprland or KWin on the same hardware |
| Idle RAM, whole session | ≤ 450 MB Minimal, ≤ 750 MB Standard |
| Boot to desktop (NVMe) | ≤ 12 s |
| Mode switch | < 300 ms, no logout |
| Fullscreen games | Direct scanout, VRR, no compositor overhead |

## 12. Open questions

- Hosting and domain for the apt repo, recipes and downloads (this also fixes the D-Bus namespace, a `space.lugh.*` placeholder for now).
- License: GPL-3.0-or-later proposed (ADR-022).
- Developer profile IDE: VSCodium, VS Code or Zed, or let the user pick?
- NVIDIA driver: offer at install (with MOK enrollment) or post-install only?
- File manager: keep `pcmanfm-qt` or build **Lugh Files** (ADR-024)?
