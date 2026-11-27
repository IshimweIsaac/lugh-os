<p align="center">
  <img src="branding/logo/lugh-logo.svg" width="96" alt="Lugh">
</p>

# Lugh OS

Lugh is a Debian-based desktop OS: easy for people coming from Windows, fast and hackable for Linux people, and with every feature optional. It is built on Debian 13 "trixie", Wayland only, Btrfs with snapshots, and Debian's signed Secure Boot chain. See the [vision](docs/VISION.md).

> **Status: Phase 1 — Desktop v0, in progress.** The live ISO boots to the Lugh desktop (`lugh-shell` on Hyprland, `lugh-greeter` on greetd) in a VM. There is no installer yet. See the [roadmap](docs/ROADMAP.md) and the [Phase 1 status note](docs/releases/phase-1.md).

## Quick start

Host setup is in [docs/dev/setup.md](docs/dev/setup.md). ISOs and packages build inside a Debian trixie container; the host only needs a container engine and QEMU.

```sh
make help           # every target
make iso            # build out/lugh-<version>-amd64.iso
make run-uefi       # boot it in QEMU
make test-boot      # headless boot test (UEFI, UEFI + Secure Boot, BIOS)
make test-desktop   # boot to the desktop and drive it
make preview        # run the shell in a window, no VM
```

## Repository

| Path | Contents |
|---|---|
| `docs/` | Vision, roadmap, architecture, decisions, design system, phase plans, specs, [developer guides](docs/dev/) |
| `crates/` | Rust workspace: `lugh-common`, `lugh-shell-core`, `lugh-greetd`, `lugh-shell-devd` |
| `ui/` | QML apps with Rust/cxx-qt cores: `shell/`, `greeter/`, and `components/` (LughUI) |
| `iso/` | live-build config |
| `packaging/` | Debian packages and the apt repo |
| `branding/` | Logo, wallpapers, GRUB and Plymouth themes |
| `scripts/`, `tests/` | Build, run and test scripts; QEMU boot tests |

The full layout is in [ARCHITECTURE.md](docs/ARCHITECTURE.md). Contribution rules are in [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[GPL-3.0-or-later](LICENSE) (ADR-022 in [DECISIONS.md](docs/DECISIONS.md), awaiting final confirmation).
