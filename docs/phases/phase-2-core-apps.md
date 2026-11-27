# Phase 2 — Core apps

> Status: **Draft** · Size: **L** · Depends on: Phase 1 · Specs: [settings](../specs/settings.md), [tasks](../specs/tasks.md), [lughfile](../specs/lughfile.md), [shell](../specs/shell.md) · Decisions: ADR-006, 007, 012, 015, 018, 026

## Goal

Users manage the whole machine with Lugh's own tools. **Lugh Settings** covers appearance, displays, input, sound, network, Bluetooth, power, users, default apps and accessibility, and switches between **Lugh, Classic and Focus** modes (best effort on Hyprland). **Lugh Tasks** shows every app and process with live graphs and gives full control of systemd services, including validated unit editing with history and one-click revert. The **Lughfile** arrives: `lugh export`, `lugh sync` to a git remote, `lugh apply` on another machine.

## Scope

**In:** `lugh-settings` + `lugh-settingsd`; Classic and Focus layouts on Hyprland with documented limitations; `lugh-tasks` + `lugh-tasksd`; `lugh` CLI + `lugh-configd` with `lugh.toml` schema v1; Welcome offers all three modes.

**Out:** Store and Bridge sections of the Lughfile and Store-driven updates (Phase 3; Settings → Updates runs `pkcon` until then); quarantine actions in Tasks (Phase 4); complete Classic/Focus with window-button placement, snap layouts and Task View (Phase 5); parental controls.

## Deliverables

| Deliverable | Path | Package |
|---|---|---|
| Settings UI / daemon (`space.lugh.Settings1`) | `ui/settings/`, `crates/lugh-settingsd/` | `lugh-settings`, `lugh-settingsd` |
| Classic and Focus layouts + Hyprland profiles | `ui/shell/`, `ui/shell/hypr/` | `lugh-shell`, `lugh-session` |
| Tasks UI / daemon (`space.lugh.Tasks1`) | `ui/tasks/`, `crates/lugh-tasksd/` | `lugh-tasks`, `lugh-tasksd` |
| `lugh` CLI / config daemon (`space.lugh.Config1`) | `crates/lugh-cli/`, `crates/lugh-configd/` | `lugh-cli`, `lugh-configd` |
| Polkit policies for settings, tasks, config | `packaging/` | in the respective packages |
| `lugh.toml` JSON Schema v1 | generated from the Rust types | `lugh-cli` |

## Work

1. **lugh-settingsd:** owns `~/.config/lugh/desktop.toml` (v0 → v1) and emits change signals so the shell re-themes live. Backends sit behind traits so Phase 5 can swap Hyprland for `lugh-compositor`. Shares the NetworkManager, BlueZ and audio code with the shell's Rust core. API and backends: [settings spec](../specs/settings.md).
2. **lugh-settings UI:** sidebar with search over all settings (< 30 ms), every page with empty, loading and error states, deep links (`lugh-settings --page displays`). Display changes revert after 15 s unless confirmed.
3. **Modes on Hyprland:** `Settings1.SetMode` → the shell swaps layout and settingsd loads the matching generated Lua profile with `hyprctl reload config-only` (ADR-026), in < 300 ms without logout. Classic: bottom taskbar, Start menu, Alt+Tab. Focus: thin bar or none, runner, tiling by default. Limitations to document: window-button placement follows each app's decorations, no snap layouts, static Task View.
4. **lugh-tasksd:** unprivileged user collector plus a D-Bus-activated system service for privileged actions. Groups processes by cgroup so `app-lugh-*` scopes (ADR-015) show as apps. CPU, memory, disk, GPU (DRM fdinfo; NVML when present), temperatures, battery. Samples only while a client is subscribed. Process actions, service control, unit editing as drop-in overrides validated with `systemd-analyze verify` before apply, versioned history and revert, journal logs, boot analysis. Details: [tasks spec](../specs/tasks.md).
5. **lugh-tasks UI:** Apps, Performance, Services, Startup and Logs tabs; unit editor with highlighting, validation panel and diff; Ctrl+Shift+Esc opens it; privileged actions show a lock icon before the click.
6. **Lughfile (ADR-018):** `export`, `diff`, `apply [--dry-run]`, `sync`, `status`. Export never includes secrets (deny-list + scanner). Apply asks polkit once, is idempotent, backs up conflicting dotfiles and takes a snapper pre/post snapshot. Sync is plain git with the user's own credentials. Format: [lughfile spec](../specs/lughfile.md).

## Acceptance criteria

1. Every Settings page works on real hardware and applies without logout (language change says so).
2. An unconfirmed display change reverts after 15 s.
3. Lugh → Classic → Focus → Lugh takes < 300 ms each and keeps every window open; limitations are in the release note.
4. Tasks lists every shell-launched app under its name and icon, matching `systemctl --user list-units 'app-lugh-*'`.
5. Per-process GPU usage shows on Intel and AMD, and on NVIDIA with the proprietary driver.
6. An invalid edit to `ssh.service` is rejected with the error line; a valid override applies, appears in history, and Revert restores it (`systemctl cat ssh`).
7. Live logs follow a unit with < 500 ms latency; boot analysis matches `systemd-analyze blame`.
8. `lugh export && lugh sync --init <url>` creates a repo with no secrets.
9. On a fresh install, `lugh sync --init <url> && lugh apply --yes` reproduces packages, Flatpaks, services, desktop settings and dotfiles; `lugh status` reports no drift; a second `apply` does nothing.
10. Every privileged action prompts through polkit; unprivileged users can't edit system units.

## Testing

- Unit: Lughfile plan, export filter, schema, secret scanner, cgroup → app mapping, fdinfo parsing fixtures, unit history and revert.
- QEMU integration: `lugh apply` round-trip from a fixture; `busctl` against `Tasks1` for edit/validate/apply/revert; mode switch with screenshot diff.
- Manual: multi-monitor at mixed scales, touchpads, second user lifecycle, Lughfile between two machines, keyboard-only and Orca.

## Performance budget

| Metric | Budget |
|---|---|
| Settings cold start → interactive | ≤ 400 ms |
| Tasks cold start → first data | ≤ 300 ms |
| Tasks overhead while open (1 Hz, 300 processes) | ≤ 2 % of one core |
| `lugh-tasksd` / `lugh-settingsd` idle RSS | ≤ 15 MB each; exit when idle |
| Mode switch | ≤ 300 ms |
| `lugh diff` | ≤ 1 s |
| Idle session RAM (Minimal) | no regression from Phase 1 |

## Risks

| Risk | Mitigation |
|---|---|
| Classic/Focus on Hyprland feel half-done | label "Preview"; list limitations; full versions are the Phase 5 headline |
| `systemd-analyze verify` misses runtime errors | history and revert always; optional auto-revert if the unit fails within 10 s of restart |
| GUI unit editing as root | polkit `auth_admin`; daemon validates unit names and paths; writes only under systemd unit dirs |
| `apt-mark showmanual` is noisy | subtract the profile closure and a build-time base manifest |
| Dotfile linking clobbers files / secrets pushed | back up first, `--dry-run` from the GUI; deny-list, scanner, private-repo hint |
| No per-process network stats without eBPF | state the limit; eBPF collector later |

## Exit checklist

Global definition of done ([ROADMAP](../ROADMAP.md)), plus: `Settings1`, `Tasks1` and `Config1` documented in their specs with CLI equivalents and polkit policies; settings, tasks, lughfile and shell specs updated; `docs/releases/phase-2.md` written.
