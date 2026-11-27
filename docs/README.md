# Lugh OS documentation

## Start here

| Doc | Answers |
|---|---|
| [VISION](VISION.md) | What Lugh is, for whom, and the performance targets |
| [ROADMAP](ROADMAP.md) | The eight phases and their order |
| [ARCHITECTURE](ARCHITECTURE.md) | How the pieces fit, repo layout, interfaces |
| [DECISIONS](DECISIONS.md) | Every major decision and why (ADRs) |
| [DESIGN-SYSTEM](DESIGN-SYSTEM.md) | Color, type, spacing, motion, states, modes; [Lugh mode](design/lugh-mode.md) |

## Developer guides (`dev/`)

| Guide | Covers |
|---|---|
| [setup](dev/setup.md) | Host setup, make targets, CI, troubleshooting |
| [testing-desktop](dev/testing-desktop.md) | `make test-desktop`: driving the desktop in a VM |
| [hyprland](dev/hyprland.md) | The interim compositor: config, session, keybinds |
| [shell-performance](dev/shell-performance.md) | Shell budgets and how to measure them |
| [packaging](dev/packaging.md) | The Debian packages and the apt repo |
| [signing](dev/signing.md) | Repo signing keys |
| [btrfs-layout](dev/btrfs-layout.md) | Planned partitions, subvolumes, snapper, rollback |

Component READMEs: [ui/shell](../ui/shell/README.md), [ui/greeter](../ui/greeter/README.md), [ui/components API](../ui/components/API.md), [iso](../iso/README.md), [boot test](../tests/boot/README.md).

## Plans and specs

- [phases/](phases/): what each phase builds and its exit checklist.
- [specs/](specs/): how each component works (system base, build and release, shell, shell bridge, compositor, installer, Windows Setup, settings, store, Lughfile, Shield, Bridge, Tasks).
- [releases/](releases/): one status note per phase.

## Conventions

- Each doc shows its status at the top: **Draft**, **Approved** or **Implemented**.
- Decisions go in DECISIONS.md; other docs link to the ADR instead of repeating its reasoning.
- Placeholder names: D-Bus `space.lugh.*`, repo `repo.lugh`, until a domain is chosen.
