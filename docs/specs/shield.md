# Lugh Shield (Quarantine) — Spec

> Status: **Draft** · Owner phases: **4** (sandbox, folder and process quarantine), **5** (window isolation, quarantine borders) · Related ADRs: ADR-004, ADR-007, ADR-015, ADR-016, ADR-017

## Purpose

Open anything untrusted (an app, a downloaded `.exe`, a USB folder, a cloned repo) with one click, keep it away from your files, network and screen, then keep or throw away what it changed. Not started.

- **Daemon:** `lugh-shieldd` (session bus `space.lugh.Shield1`), plus `lugh-shield-netd`, a polkit-gated system helper for nftables.
- **UI:** `lugh-shield` (sessions, review) and right-click entries in the file manager, launcher, panel and Tasks. **CLI:** `lugh shield`.

## Threat model

Protects against an untrusted program: reading or encrypting personal files, stealing keys and cookies; exfiltrating over the network (in profiles without network); persisting itself (writes land in a throwaway layer); keylogging, screenshotting or reading other apps' clipboard (fully from Phase 5); and accidental runs of marked downloads.

Not a goal, and told to users: Shield is not an antivirus (it contains, it doesn't detect); no protection from kernel or hardware exploits (use a VM); permissions you grant are real; an already-running process can only be frozen, cut, limited or killed, then relaunched in quarantine.

## Requirements

### Functional
| ID | Requirement |
|---|---|
| FR-1 | Open in Quarantine for apps, executables, scripts, `.exe`/`.msi` (via Bridge), AppImages and files (opened with the default app inside the sandbox). |
| FR-2 | Profiles Strict, Standard (default), Net, Custom (§Profiles); default chosen in Settings → Privacy. |
| FR-3 | Writes go to a session overlay; Review changes keeps, discards or opens each file. |
| FR-4 | Quarantined folders: everything opened from them runs in quarantine; the folder is badged. |
| FR-5 | Optional auto-quarantine of browser downloads in `~/Downloads` (off by default). |
| FR-6 | Running-process actions: Freeze/Resume, Cut network, Limit CPU/RAM, Kill, Relaunch in Quarantine. |
| FR-7 | Quarantined windows are marked (stripes, shield icon, title prefix): Phase 5 compositor, interim in §Wayland isolation. |
| FR-8 | Quarantined GUI apps can't read others' clipboard, capture the screen or grab global shortcuts (Phase 5; interim in Phase 4). |
| FR-9 | Session list with profile, resources and network use; Stop and Review. |
| FR-10 | "Trust this file" removes the mark after a confirmation that explains it. |
| FR-11 | Local audit log of sessions. |
| FR-12 | Any Bridge bottle or `.exe` can run quarantined. |

### Non-functional
- **NFR-1** ≤ 150 ms launch overhead.
- **NFR-2** No resident process without sessions (D-Bus activated, exits 30 s after the last).
- **NFR-3** No setuid binaries; unprivileged user namespaces plus one polkit-gated helper.
- **NFR-4** Quarantine is never shown by color alone.
- **NFR-5** Sessions survive a crash or reboot and stay reviewable.

## Design

### Profiles
| Permission | Strict | Standard | Net | Custom |
|---|---|---|---|---|
| Home | none (empty tmp home) | only the opened item, read-only | only the opened item, read-write via overlay | chosen folders, RO/RW |
| Writes | overlay, discarded | overlay, reviewed | overlay, reviewed | overlay or direct |
| Network | none | none | internet only (no LAN, no host loopback) | none / internet / full |
| Wayland | isolated | isolated | isolated | yes/no |
| Clipboard | none | user paste into the app only | same | in / in+out |
| Audio | none | output | output | out / in+out |
| Camera, mic, USB, input devices | no | no | no | per device |
| GPU | no (software) | render node | render node | yes/no |
| D-Bus | none | portals + notifications (xdg-dbus-proxy) | same | custom |
| Seccomp | strict (no ptrace, keyctl, bpf, mount, userns) | Lugh default | Lugh default | default/strict |
| Limits | 2 cores, 2 GB, 50 pids | 4 cores, 4 GB, 500 pids | same | custom |

All sessions share `lugh-shield.slice`, capped at 50% CPU and RAM by default.

### Mechanisms (ADR-017)
- `lugh-shieldd` starts a transient scope `app-lugh-shield-<appid>-<id>.scope` in `lugh-shield.slice`, running `bwrap` (new user/pid/ipc/uts/cgroup namespaces, optional net namespace, read-only `/usr`, filtered `/etc`, tmpfs `$HOME`, seccomp filter from libseccomp), then `lugh-shield-init` inside, which applies a Landlock allow-list, drops capabilities, sets `no_new_privs` and execs the target.
- **Overlay:** each read-write grant is an unprivileged overlayfs (kernel ≥ 5.11) with `upper` under `~/.local/share/lugh/shield/sessions/<id>/`. Real files are never modified.
- **Network:** none = empty net namespace; internet-only = `pasta` with RFC1918, link-local and host loopback blocked.
- **Running processes:** freeze/thaw via systemd `Freeze()`/`Thaw()` on the app's scope (every app has one, ADR-015); limits via `SetUnitProperties`; network cut via an nftables `socket cgroupv2 … drop` rule in table `inet lugh_shield`, added by `lugh-shield-netd`; kill = SIGTERM, SIGKILL after 5 s; relaunch = kill after confirmation and rerun the same command in the chosen profile.

### Marks and folder quarantine
- Mark: xattr `user.lugh.quarantine` with JSON `{v, src, by, t, profile}`; on filesystems without user xattrs (FAT, exFAT, NTFS) a sidecar `~/.local/share/lugh/shield/marks.db` keyed by volume UUID + path.
- The file manager, launcher and `lugh-open` (default opener for executables) check a file and its ancestors and launch marked items through Shield.
- Downloads: browsers don't set xattrs, so when enabled `lugh-shieldd` watches `~/Downloads` and marks new files from browsers (source URL best effort).
- Marks are advisory: running a file from a terminal bypasses them.

### Review changes
On session end or on demand, the overlay uppers are scanned for created, modified and deleted files. Per file: Keep (atomic copy; modified originals backed up in the session), Discard, Show (sandboxed preview), Compare (text diff); bulk keep/discard per folder. Suspicious changes (autostart, shell rc files, `~/.config/systemd/user`, `~/.local/bin`, browser profiles, executables) are labeled and default to Discard. Unreviewed sessions are discarded after 7 days (configurable), with notice.

### Wayland isolation
- **Phase 5:** Shield creates a `wp-security-context-v1` socket per session (`sandbox_engine = space.lugh.shield`); lugh-compositor marks and isolates it ([compositor](compositor.md) §Shield enforcement).
- **Phase 4 (interim, Hyprland):** each GUI session runs in a nested `cage` as one window, with its own clipboard and no screencopy of the host. A Hyprland window rule on `lugh-shield-*` gives it the danger border and title prefix. One frame per session; no native window behaviour.
- Each session gets its own Xwayland (inside cage in Phase 4, per security context in Phase 5).

### Bridge integration
"Run in Quarantine" on an `.exe` creates a throwaway bottle in the overlay (Standard, no network). Existing bottles can run quarantined with their directory overlaid. Installers from outside the signed catalog install quarantined by default ([bridge](bridge.md)).

### D-Bus `space.lugh.Shield1` (`/space/lugh/Shield1`)
| Member | Notes |
|---|---|
| `Run(s target, as args, s profile, a{sv} options) → o session` | target: desktop ID, path or URI; options `grants`, `network`, `limits` |
| `ListSessions() → ao` | session objects: `Profile`, `Target`, `Pids`, `Network`, `StartedAt`, `Stop()`, `ListChanges()`, `Keep(as)`, `Discard(as)` |
| `Mark(s path, a{sv})`, `Unmark(s path)`, `GetMark(s path) → a{sv}` | |
| `ProcessAction(s scope, s action, a{sv} params)` | `freeze`, `thaw`, `netcut`, `netrestore`, `limit`, `kill`, `relaunch` |
| `ListProfiles() → aa{sv}`, `SaveProfile(s name, a{sv} spec)` | |
| signals `SessionStarted(o)`, `SessionEnded(o, u changes)` | |

polkit: `space.lugh.shield.netcut` (no prompt for own scopes, admin otherwise), `space.lugh.shield.process-system` (admin). Running sandboxes needs no privilege.

### CLI
`lugh shield run [--profile …] [--grant path:rw] [--net none|internet|full] -- cmd`, `open`, `list`, `review <session> [--keep …|--discard-all]`, `stop`, `mark|unmark|status <path>`, `freeze|thaw|netcut|netrestore|kill <pid|app-id|scope>`, `profiles`, `log`.

### Audit log
JSON lines in `~/.local/state/lugh/shield/audit.jsonl` (rotated at 10 MB): start/end, target hash, profile, network mode, kept files. Local only; shown as History in the app.

## UX
- Entry points: right-click "Open in Quarantine", Bridge "Run in Quarantine", the Tasks process menu, Shift+Enter in the launcher, Super+Shift+Q on the focused app ([shell](shell.md)).
- A skippable launch sheet shows the profile in plain words ("Can't see your files · No internet · Changes reviewed at the end") with an Advanced expander.
- While running: shield indicator with a count in the panel; live CPU, RAM and network in the app. On close: "Notepad++ (Quarantine) closed · 12 changes · [Review] [Discard all]".
- Review: tree of changes with created/modified/deleted icons and per-row Keep/Discard; ↑/↓, K, D, Enter apply.
- Errors explain the fix, e.g. "Couldn't start quarantine: user namespaces are disabled on this system. [How to fix]".

## Security & privacy
Namespaces + Landlock + seccomp + `no_new_privs` + dropped capabilities; no single layer is relied on. Needs unprivileged user namespaces (Debian default); if restricted later, Lugh ships an AppArmor profile for `bwrap`. Documented residual surfaces: GPU drivers (Strict disables GPU), PipeWire output (Strict disables audio), portals (grants are explicit). Isolation is part of the Phase 5 security review.

## Testing
- Escape suite in a VM, per profile: read `~/.ssh/id_ed25519`, write `~/.bashrc`, connect to `1.1.1.1` and the LAN gateway, read the clipboard, screencopy, ptrace a host process, create a user namespace, open `/dev/input`. Each must fail as the profile table says.
- Overlay round-trips (create/modify/delete/rename, keep/discard, crash mid-session).
- Process actions: freeze stops CPU, netcut drops connections within 100 ms, relaunch keeps args. Launch overhead benchmark (NFR-1).

## Open questions
- GPU on by default in Standard (proposed: yes; Strict: no)?
- A microVM profile (libkrun, Firecracker) after beta?
