# Lugh: Architecture

How the pieces fit. Reasons are in [DECISIONS.md](DECISIONS.md); detail per piece in `specs/`.

## 1. Layers

```
┌──────────────────────────────────────────────────────────────────────────┐
│  Apps (QML + Rust/cxx-qt): Settings · Store · Tasks · Bridge · Shield    │
├──────────────────────────────────────────────────────────────────────────┤
│  lugh-shell (QML + lugh-shell-core)   lugh-greeter (QML)   Calamares     │
├──────────────────────────────────────────────────────────────────────────┤
│  Compositor: Hyprland (Phases 1–4) → lugh-compositor (Phase 5+)          │
│  + xdg-desktop-portal-(hyprland|lugh) · Xwayland                         │
├──────────────────────────────────────────────────────────────────────────┤
│  Lugh daemons (Rust, D-Bus, polkit): stored · bridged · shieldd ·        │
│  tasksd · configd · settingsd · updated                                  │
├──────────────────────────────────────────────────────────────────────────┤
│  systemd · PipeWire · NetworkManager · BlueZ · UPower ·                  │
│  power-profiles-daemon · PackageKit · Flatpak · fwupd · snapper · greetd │
├──────────────────────────────────────────────────────────────────────────┤
│  Debian 13 · newer kernel/Mesa from the Lugh repo · Btrfs                │
└──────────────────────────────────────────────────────────────────────────┘
```

## 2. Components

| Component | Binary / bus name | Spec | Phase |
|---|---|---|---|
| ISO and base system | live-build config in `iso/` | [system-base](specs/system-base.md), [build-and-release](specs/build-and-release.md) | 0 |
| Branding | `lugh-branding` | [DESIGN-SYSTEM](DESIGN-SYSTEM.md) | 0 |
| Shell | `lugh-shell`, `space.lugh.Shell1` | [shell](specs/shell.md), [shell-bridge](specs/shell-bridge.md) | 1 |
| Greeter | `lugh-greeter` | [shell](specs/shell.md) | 1 |
| Session | `lugh-session` | [dev/hyprland](dev/hyprland.md) | 1 |
| Installer | `calamares` + Lugh config | [installer](specs/installer.md) | 1 |
| Settings | `lugh-settings`, `space.lugh.Settings1` | [settings](specs/settings.md) | 2 |
| Tasks | `lugh-tasks`, `space.lugh.Tasks1` | [tasks](specs/tasks.md) | 2 |
| Lughfile | `lugh`, `space.lugh.Config1` | [lughfile](specs/lughfile.md) | 2 |
| Store | `lugh-store`, `space.lugh.Store1` | [store](specs/store.md) | 3 |
| Bridge | `lugh-bridge`, `space.lugh.Bridge1` | [bridge](specs/bridge.md) | 3 |
| Updates | `space.lugh.Update1` | [system-base](specs/system-base.md) | 3 |
| Shield | `lugh-shield`, `space.lugh.Shield1` | [shield](specs/shield.md) | 4 |
| Compositor + portal | `lugh-compositor`, `xdg-desktop-portal-lugh` | [compositor](specs/compositor.md) | 5 |
| Windows Setup | `LughSetup.exe` | [windows-setup](specs/windows-setup.md) | 6 |

`space.lugh.*` is a placeholder until a domain is chosen. D-Bus APIs carry a version suffix (`…1`); breaking changes bump it.

## 3. Communication

```
 lugh-store ──D-Bus──▶ lugh-stored ──▶ PackageKit / libflatpak / lugh-bridged
 lugh-tasks ──D-Bus──▶ lugh-tasksd ──▶ /proc, DRM fdinfo, systemd1, journald
 Shield UI / shell ──D-Bus──▶ lugh-shieldd ──▶ bwrap, systemd scopes, nftables
 lugh CLI / Settings ──D-Bus──▶ lugh-configd ──▶ stored, bridged, settingsd, systemd1
 lugh-shell ──Wayland──▶ compositor (layer-shell, foreign-toplevel, session-lock; Hyprland IPC for now)
 lugh-shell ──D-Bus──▶ NetworkManager, BlueZ, UPower, PipeWire, logind, MPRIS, Notifications
```

1. **UIs never touch the system directly**; they call a daemon. The shell is the exception for desktop plumbing, through the Qt-free `lugh-shell-core` (ADR-027).
2. **Privileged actions go through polkit**, one action ID per operation (e.g. `space.lugh.tasks.unit-edit`). The polkit agent lives in the shell.
3. System-bus daemons: `stored`, `tasksd`, `updated`, `configd` (system part). Session-bus: `bridged`, `shieldd`, `settingsd`, `configd` (user part).
4. Daemons are D-Bus-activated and exit when idle, which keeps idle RAM low.
5. Every daemon API has a CLI equivalent (`lugh store …`, `lugh tasks …`, `lugh shield …`).

## 4. Session

- greetd runs `lugh-greeter` (in cage) and then `lugh-session`, which starts Hyprland and tears the session down when it exits.
- The compositor starts `lugh-session.target`; `lugh-shell.service` is bound to it and restarted by systemd on a crash.
- Every app launched by the shell runs in a transient scope `app-lugh-<appid>-<id>.scope` (ADR-015). Planned: Shield apps in `lugh-shield.slice`, Wine bottles in `app-lugh-bridge-<bottle>-<id>.scope`.

## 5. Wayland protocols

| Protocol | Used by | Hyprland | lugh-compositor |
|---|---|---|---|
| `wlr-layer-shell-unstable-v1` | panel, launcher, notifications, OSD | yes | yes |
| `wlr-foreign-toplevel-management` / `ext-foreign-toplevel-list` | panel apps, Alt+Tab | yes (shell uses Hyprland IPC) | yes |
| `ext-workspace-v1` | workspaces, overview | Hyprland IPC instead | yes |
| `ext-session-lock-v1` | lock screen | not yet (ADR-029) | yes |
| `wp-security-context-v1` | Shield window isolation | unverified | enforced |
| `ext-image-copy-capture` / `wlr-screencopy` | screenshots | yes | yes, blocked for quarantined clients |
| `lugh-shell-v1` (ours, planned in `protocols/`) | modes, window marks, quarantine borders | n/a | yes |

## 6. Repository

```
docs/          documentation
iso/           live-build config
branding/      logo, wallpapers, GRUB, Plymouth, os-release
packaging/     debian/ dirs per package, apt repo config
crates/        Rust workspace
  lugh-common/       shared types, D-Bus helpers
  lugh-shell-core/   shell services, launcher, window-manager adapter (no Qt)
  lugh-shell-devd/   the core over a WebSocket, for the preview
  lugh-greetd/       greetd client and greeter backend
ui/            QML apps with small Rust/cxx-qt cores
  components/        LughUI, the shared design-system module
  shell/             lugh-shell, its Hyprland config (hypr/) and session files (session/)
  greeter/           lugh-greeter
  hello/             cxx-qt toolchain smoke test
scripts/       build, run, preview and test scripts; build container
tests/         QEMU boot test, toolchain container
protocols/ installer/ windows-setup/ recipes/   placeholders for later phases
```

## 7. Data locations

| What | Where |
|---|---|
| Shell settings | `~/.config/lugh/` |
| Lughfile (planned) | `~/.config/lugh/` (git repo), optional `/etc/lugh/system.toml` |
| Bridge bottles and runners (planned) | `~/.local/share/lugh/bridge/` |
| Shield overlays (planned) | `~/.local/share/lugh/shield/sessions/<id>/` |
| Logs | journald (`journalctl --user -u lugh-shell`) |

## 8. Security

- No setuid binaries of our own; privilege only through polkit and system daemons.
- Secure Boot through Debian's signed shim, GRUB and kernel. Our own kernel builds would need a MOK ([system-base](specs/system-base.md)).
- Signed apt repo ([dev/signing](dev/signing.md)); signed official Bridge recipes.
- Wayland only: apps can't read each other's input or screen without portals.

## 9. Performance

- Daemons activate on demand and exit when idle.
- The shell is one QML process with the threaded render loop and no web views. Budgets and measurement: [dev/shell-performance](dev/shell-performance.md).
- The compositor targets direct scanout, damage tracking, vblank-aligned frames and VRR.
