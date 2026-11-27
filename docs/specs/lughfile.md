# Lughfile — Spec

> Status: **Draft** · Owner phase: **2** (CLI, export/apply/sync) · extended in **3** (store/bridge entries, installer restore) · Related ADRs: ADR-007, ADR-009, ADR-018, ADR-019

## Purpose

Your Lugh setup (apps, Windows apps, services, desktop look, dotfiles) in a small git folder. On a fresh install, paste the repo URL and get your system back.

Declarative-ish: Lugh makes the system match what the file describes, but versions come from the repos at apply time and things outside the file are left alone unless you prune. No account, no background syncing unless enabled.

- **CLI:** `lugh`
- **Daemon:** `lugh-configd`, session and system bus parts, both `space.lugh.Config1`
- **GUI:** Settings → Lughfile ([settings](settings.md)); installer restore ([installer](installer.md))

## Requirements

| ID | Requirement |
|---|---|
| FR-1 | `lugh init` creates `~/.config/lugh/` as a git repo with a commented `lugh.toml`, `.lughignore`, `dotfiles/`, `bridge/`. |
| FR-2 | `lugh export` captures user-installed apt packages, Flatpaks, Bridge apps, changed services, `desktop.toml`, tracked dotfiles. |
| FR-3 | `lugh diff` shows the plan. |
| FR-4 | `lugh apply` is idempotent. |
| FR-5 | `apply` removes only what Lugh previously added from this Lughfile; anything else needs `--prune`. |
| FR-6 | `lugh sync` pulls/pushes to any git remote over HTTPS or SSH. |
| FR-7 | Secrets are never written: fixed deny list, `.lughignore`, and a token scanner on commit. |
| FR-8 | `lugh rollback` reverts the last apply (Btrfs snapshot for system changes, git for files). |
| FR-9 | Restore from a repo URL in the installer / first boot (Phase 3). |
| FR-10 | Optional admin-owned `/etc/lugh/system.toml` for machine-wide settings and packages. |
| FR-11 | Versioned schema with automatic migration (backup + printed summary). |
| FR-12 | Store, Settings and Bridge record user changes automatically (`[lugh] track_changes = false` to stop). |
| NFR-1 | `lugh diff` ≤ 2 s for 300 entries, no network unless `--refresh`. |
| NFR-2 | Apply is transactional per backend; a failed step stops later steps; summary lists exactly what changed. |
| NFR-3 | Nothing runs when idle; auto-sync is a systemd user timer. |
| NFR-4 | Output readable without color; `--json` for scripts. |

## Layout

```
~/.config/lugh/          git repo
├── lugh.toml            the Lughfile
├── desktop.toml         owned by lugh-settingsd, included by lugh.toml
├── .lughignore          gitignore syntax
├── dotfiles/            mirrors $HOME
├── bridge/              bottle manifests (not bottles)
└── hooks/               optional pre-/post-apply scripts, opt-in
~/.local/state/lugh/     not in git: state.json (what Lugh added, from which commit), last plan, logs, backups
```

## `lugh.toml` schema v1

```toml
schema = 1

[lugh]
name = "my-laptop"               # label, not hostname
track_changes = true
include = ["desktop.toml"]

[sync]
remote = "git@github.com:you/lugh-config.git"
branch = "main"
auto = "off"                     # off | daily | on-change

[packages]                       # apt
install = ["git", "ripgrep", "steam-installer"]
remove  = ["nano"]               # removed only with confirmation

[flatpak]
install = ["org.kde.krita", { id = "com.spotify.Client", scope = "user" }]

[bridge]
apps = [{ recipe = "ea-app", profile = "gaming" }, { manifest = "bridge/my-tool.toml" }]

[services]
user.enable   = ["syncthing.service"]
system.enable = ["docker.service"]   # needs admin

[desktop]                        # inline values override desktop.toml
mode = "lugh"

[dotfiles]
method = "symlink"               # symlink | copy
extra = [{ source = "dotfiles/special/ssh_config", target = "~/.ssh/config", mode = "0600" }]

[shell]
default = "zsh"

[machine."gaming-pc"]            # applied only on that hostname
packages.install = ["nvidia-driver"]
```

`/etc/lugh/system.toml` uses the same `[packages]`, `[flatpak]` (system scope) and `[services.system]` tables plus `[system] hostname, timezone, locale, keyboard`. Applied with `sudo lugh apply --system` or from Settings (polkit `space.lugh.config.apply-system`).

## Apply

1. Load `lugh.toml`, includes and matching `[machine.*]`; validate with line-numbered errors.
2. Read current state; plan actions tagged `add | remove | change | link | skip(reason)`.
3. Confirm (`--yes` skips); save the plan.
4. Snapper pre-apply snapshot if the plan touches the system.
5. Execute: repos → apt (one PackageKit transaction) → Flatpak → services → Bridge apps → desktop (via settingsd) → dotfiles → shell → post-apply hook.
6. Record added items in `state.json` with the Lughfile commit; print summary; non-zero exit on any failure.

Removal: an item dropped from the Lughfile is removed only if `state.json` says Lugh added it. `--prune` also removes unlisted user-installed packages, never the protected base set ([system-base](system-base.md)). A real file at a dotfile target is moved to a timestamped backup, never overwritten.

## Export

apt: manually marked packages minus the base/profile set. Flatpak: apps, not runtimes. Bridge: manifests only. Services: units differing from vendor preset. Dotfiles: opt-in only via `lugh track <path>`; export never sweeps `$HOME`.

## Secrets

- Fixed deny list: `~/.ssh/id_*`, `*.pem`, `*.key`, `~/.gnupg/`, keyrings, browser profiles, `.netrc`, `gh` hosts file, `.env*`.
- `lugh sync` scans staged files for tokens, key headers and high-entropy assignments and refuses to commit on a hit (`--allow <path>` overrides). It warns if a GitHub remote is public.

## Sync

- `lugh sync` = auto-message commit → `pull --rebase` → push. Auth via SSH keys, HTTPS with libsecret credentials, or `gh auth`.
- Conflicts leave a normal git conflict state with guidance; `--abort` undoes, `--resolve union` merges list fields.
- `lugh-sync.timer` exists only when `[sync] auto` is set; a failure notifies once.

## Restore at install (Phase 3)

The installer's "Restore from my Lughfile" page takes a git URL (+ optional key/token, stored only in the new user's keyring), clones into `~/.config/lugh/`, and enables user unit `lugh-firstboot-apply.service`, which runs `lugh apply --yes --from-installer` after first login with a progress window. Bridge apps can be deferred. A full plan is shown before applying.

## Schema versions

`schema = N`. Older files migrate in memory and are written back after apply/export with `lugh.toml.schemaN.bak`. Newer than supported → "Update Lugh to use this Lughfile".

## D-Bus `space.lugh.Config1`

| Member | Notes |
|---|---|
| `Plan(a{sv}) → s plan_json` | |
| `Apply(s plan_id, a{sv}) → o job` | system parts need `space.lugh.config.apply-system` |
| `Export(a{sv}) → as files` | |
| `Record(a{sv})` | called by Store, Settings, Bridge |
| `Sync(a{sv}) → o job` | |
| `Rollback(a{sv}) → o job` | system parts need `space.lugh.config.rollback` |
| `Status() → a{sv}` | clean/dirty, ahead/behind, last apply |
| signal `StateChanged()` | |

## CLI

```
lugh init [--remote <url>]
lugh status | export [--dry-run] | diff [--system] | edit
lugh apply [--yes] [--prune] [--system] [--only packages,flatpak,bridge,services,desktop,dotfiles]
lugh rollback [--to <apply-id>]
lugh sync [--resolve union] [--abort]
lugh track|untrack <path>
```

## UX (Settings → Lughfile)

Empty: "Keep your whole setup in one place. [Create Lughfile] [Restore from a repo]". Set up: sync status card, Sync now / Review changes / Apply. Review groups the plan by category with +/−/~ icons and labels. Errors name the fix ("authentication failed for github.com. [Set up access]"). Conflicts offer Merge automatically / Open in editor / Cancel.

## Security

System-scope apply needs admin; user scope never escalates. Hooks are off by default, and hooks new since the last apply are shown and confirmed before running.

## Testing

- Unit: schema parse/validate/migrate, planner table tests (managed/unmanaged/prune), secret scanner corpus.
- VM: apply a fixture repo; second apply does nothing; dropping an entry removes only it; rollback restores.
- Sync against a local bare repo, including conflicts. Installer restore end-to-end (Phase 3).

## Open questions

- Version pinning: post-beta (fights Debian's model).
- Bridge save data backup: probably a separate backup feature.
