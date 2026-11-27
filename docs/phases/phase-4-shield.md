# Phase 4 — Shield (quarantine)

> Status: **Draft** · Size: **L** · Depends on: Phase 3 (Store, Bridge, app scopes) · Specs: [shield](../specs/shield.md), [bridge](../specs/bridge.md), [tasks](../specs/tasks.md) · Decisions: ADR-015, 017

## Goal

Any app, file, folder or `.exe` opens in quarantine with one click. A running app can be frozen, cut off from the network, limited or killed from the shell or Tasks. Files a quarantined app changes are reviewed, then kept or discarded.

## Scope

**In:** `lugh-shieldd` (`space.lugh.Shield1`) and `lugh shield` CLI; profiles `strict`, `standard`, `net` on bubblewrap, Landlock, seccomp, overlayfs, pasta and systemd scopes (ADR-017); per-session write layer with **Review changes**; **Open in Quarantine** from the file manager, launcher, dock, Store, Bridge and Tasks; folder quarantine by xattr; optional auto-quarantine of downloads; freeze, cut network, limit, kill and **Relaunch in Quarantine**; quarantined Bridge bottles; interim GUI isolation on Hyprland (nested `cage`, best-effort border).

**Out:** compositor-enforced window isolation and striped borders (Phase 5, `wp-security-context-v1`); malware scanning (Shield is not an antivirus); sandboxing system services; sandboxing an already-running process (impossible: it must relaunch).

Threat model, profile table and the `Shield1` API live in the [shield spec](../specs/shield.md). The UI must say plainly, on first use, that Shield limits damage and does not detect malware.

## Deliverables

| Deliverable | Path | Package |
|---|---|---|
| Shield daemon + sandbox builder | `crates/lugh-shieldd/` | `lugh-shield` |
| `lugh shield` CLI | `crates/lugh-cli/` | `lugh-cli` |
| Shield UI (sessions, review, profiles, folders) | `ui/shield/` | `lugh-shield` |
| Shell and file-manager integration | `ui/shell/` | `lugh-shell`, `lugh-shield` |
| nftables table, polkit policy, default profiles | `packaging/` | `lugh-shield` |
| Hyprland interim rules | `ui/shell/hypr/` | `lugh-session` |

## Work

1. **Sandbox core:** profile TOML schema; bubblewrap argument builder (read-only system dirs, tmpfs `$HOME`, selective binds); unprivileged overlayfs with `fuse-overlayfs` and then copy-mode fallbacks; Landlock with runtime ABI detection; seccomp deny list (`ptrace`, `bpf`, `keyctl`, nested userns, TIOCSTI, …); empty netns for `strict`, pasta without LAN for `standard`; GPU render node only; filtered PipeWire and D-Bus (`xdg-dbus-proxy`).
2. **Session lifecycle:** `Run` starts the sandbox in an `app-lugh-shield-*` scope under `lugh-shield.slice` (ADR-015); `ListChanges`, `Commit`, `Discard` over the overlay (never auto-commit); 7-day retention with disk usage shown.
3. **CLI:** `run`, `open`, `ls`, `changes`, `keep`, `discard`, `mark`/`unmark`, `freeze`/`thaw`, `netcut`/`netrestore`, `limit`, `kill`.
4. **Folder quarantine:** `user.lugh.quarantine` xattr, inherited through the daemon's watcher; the launcher and `lugh-open` check the file and its ancestors; a per-mount list for filesystems without xattrs; optional auto-quarantine of `~/Downloads` and files with `user.xdg.origin.url` until **Trust this file**.
5. **Running-process controls:** freeze/thaw through systemd's cgroup freezer; network cut with an nftables cgroup rule through a polkit-gated system helper (falls back to freeze); limits through `SetUnitProperties`; relaunch captures argv, cwd and env.
6. **Bridge:** per-launch and per-bottle quarantine; overlay on the prefix so installer changes are reviewed; unknown `.exe` from a marked folder opens in a throwaway bottle.
7. **UI:** Shield app (active, history, folders, profiles, threat model); Review dialog with a file tree and text diffs; first-run explainer; shield badge on dock icons and files (never colour alone); all states per DESIGN-SYSTEM.
8. **Hyprland interim:** `--gui-nested` runs the app in `cage` so it can't read the host clipboard or capture other windows; a window tag gives quarantined windows a red border. The UI says full isolation comes with the Lugh compositor.

## Acceptance criteria

1. `lugh shield run --profile strict -- cat ~/.ssh/id_ed25519` fails.
2. `strict`: no network. `standard`: internet works, `192.168.1.1` doesn't. `net`: both work.
3. A sandboxed write in an overlay-mounted folder appears on the host only after **Keep**; **Discard** leaves the host untouched.
4. Files in a marked folder always open quarantined (a `lugh-shield.slice` scope exists).
5. With auto-quarantine on, a Firefox download opens quarantined until trusted.
6. Freeze takes a busy app to 0 % CPU within 1 s; thaw resumes it.
7. Network cut drops existing and new connections within 1 s; restore re-enables them.
8. Relaunch in Quarantine keeps arguments and working directory.
9. A Windows installer run quarantined leaves the bottle unchanged until reviewed.
10. seccomp blocks `ptrace` and nested user namespaces; no custom setuid binary is installed.
11. With `--gui-nested`, clipboard reads from the host return nothing.

## Testing

- Escape suite in CI on every change to `crates/lugh-shieldd`: read secrets, write outside the overlay, raw sockets, `ptrace`, `unshare`, TIOCSTI — all must fail.
- Network matrix per profile against local LAN and "internet" test servers.
- Overlay correctness: add, modify, delete, rename, symlinks, hardlinks, large files, xattrs; commit and discard.
- Unit: profile parsing, bwrap argument snapshots, Landlock and seccomp generation, whiteout detection.
- Manual: AppImage, shell script, git repo and `.exe` in quarantine; installer writing 1000+ files; exFAT USB marking; keyboard and screen reader; first-run explainer with a non-technical tester.

## Performance budget

| Metric | Budget |
|---|---|
| Start overhead, `strict` CLI app | ≤ 80 ms |
| Start overhead, `standard` GUI app with pasta | ≤ 200 ms |
| `lugh-shieldd` idle RSS | ≤ 15 MB; exits after 60 s with no sessions |
| Overlay sequential-write overhead | ≤ 10 % |
| Change listing, 10 000 files | ≤ 1 s |
| Idle session RAM when Shield is unused | ≤ +10 MB |

## Risks

| Risk | Mitigation |
|---|---|
| Users treat Shield as an antivirus | explainer, threat model in the app, no "safe"/"clean" wording |
| Kernel or userns escapes | updated kernel, tight seccomp, documented limit |
| Overlayfs unavailable | `fuse-overlayfs`, then copy mode with a visible notice |
| Weak GUI isolation on Hyprland | nested `cage`, honest copy, fixed in Phase 5 |
| Apps break in `strict` | GPU render node, fonts, D-Bus proxy; per-app profile step-down, remembered |
| xattrs lost on copy | watcher re-marks; browser-origin xattr also checked |
| Old overlays fill the disk | retention, size in UI, cleanup on low disk |

## Exit checklist

Global definition of done ([ROADMAP](../ROADMAP.md)), plus: acceptance criteria pass in QEMU and on one real laptop; escape suite in CI; threat model published in the spec and the app; `Shield1` documented with CLI equivalents and polkit actions; `docs/releases/phase-4.md` written.
