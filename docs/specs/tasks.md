# Lugh Tasks (Task + Service Manager) — Spec

> Status: **Draft** · Owner phase: **2** (Shield actions wired in **4**) · Related ADRs: ADR-006, ADR-007, ADR-015, ADR-017, ADR-020

## Purpose

A task manager as friendly as Windows Task Manager, as deep as Process Explorer, and a real systemd manager: see what runs, what's slow and what starts at boot, and edit services safely. Not started.

- **UI:** `lugh-tasks` (QML + cxx-qt), Ctrl+Shift+Esc in every mode.
- **Daemon:** `lugh-tasksd`. The user part (session bus) collects the user's processes; the privileged part (system bus `space.lugh.Tasks1`, polkit) handles system-wide metrics, unit editing and actions on others' processes.

## Requirements

### Functional
| ID | Requirement |
|---|---|
| FR-1 | Tabs: Apps, Processes, Performance, Services, Startup, Logs, Users. |
| FR-2 | **Apps** groups processes by systemd scope (ADR-015): icon, name, CPU, RAM, GPU, disk, network, energy impact. Bridge bottles, Shield sessions and Flatpaks are badged. Primary action: End task. |
| FR-3 | **Processes:** tree or flat list with selectable columns (PID, user, CPU, PSS/RSS, GPU, VRAM, disk R/W, net, threads, nice, I/O priority, unit, command line, start time, state). |
| FR-4 | Process actions: End, Kill, Suspend/Resume (scope freeze, else SIGSTOP), nice, ionice, affinity, open location, details (open files, maps, sockets, env with secrets masked), and Shield actions (Phase 4). |
| FR-5 | **Performance:** CPU (total, per core, frequency), RAM/swap/zram, GPU (use, VRAM, clocks, temperature, power), disks, network per interface, hwmon temperatures and fans, battery, PSI. Windows Task Manager layout: list with mini-graphs left, large graph right. |
| FR-6 | **Services:** every system and user unit, filtered by type, state and enablement; actions start/stop/restart/reload/enable/disable/mask/unmask/reset-failed and "enable and start now". |
| FR-7 | **Unit editing** with validation, history and revert (§Unit editing). |
| FR-8 | Unit details: status, main PID, memory, CPU time, tasks, highlighted unit file and drop-ins, dependency graph, live journal. Timers show next/last run in words; sockets show addresses and connections. |
| FR-9 | **Startup:** login apps (XDG autostart + user units wanted by `default.target`/`graphical-session.target`) with on/off and impact, boot-enabled services, and a boot timeline (`systemd-analyze` blame and critical chain). |
| FR-10 | **Logs:** journald viewer with live follow, filters (unit, priority, boot, time, text/regex, PID) and export. |
| FR-11 | **Users:** sessions, per-user totals, sign out (admin). |
| FR-12 | "Create service" wizard: command, restart policy, start at login/boot; shows the unit file before saving. |

### Non-functional
| ID | Requirement |
|---|---|
| NFR-1 | Daemon + UI < 1% of one core at 1 s refresh with ~400 processes; < 0.3% minimized. |
| NFR-2 | UI ≤ 120 MB, tasksd ≤ 25 MB RSS. |
| NFR-3 | Ctrl+Shift+Esc to first data ≤ 300 ms (cached totals first, deltas next tick). |
| NFR-4 | Refresh 0.5/1/2/5 s or paused; 60 s of graph history (up to 10 min). |
| NFR-5 | Virtualized tables; sort and filter < 16 ms per frame. |
| NFR-6 | Keyboard-driven, accessible tables; graphs have numeric readouts and a table alternative; colors paired with labels. |

## Design

### Collection
- Only while a client is subscribed; both daemons exit 30 s after the last client leaves. One D-Bus signal per tick carries a delta-encoded batch.
- Sources: `/proc/<pid>/{stat,smaps_rollup,statm,io}`; cgroup v2 `cpu.stat`, `memory.current`, `io.stat`, `pids.current` and `*.pressure` per scope; DRM fdinfo for GPU per process (amdgpu, i915/xe, nouveau, panfrost, msm) and NVML for NVIDIA proprietary; sysfs/hwmon for GPU totals, temperatures and fans; RAPL for system power (per-app energy is a labeled estimate from CPU + GPU time); UPower for battery; systemd1 + `systemd-analyze --json` for boot.
- Per-app network uses cgroup eBPF counters in the system part when available, otherwise only interface totals. No packet inspection.

### Unit editing
- **Override (default):** `/etc/systemd/system/<unit>.d/override.conf` (or the user path), like `systemctl edit`; vendor unit shown read-only beside it.
- **Full edit (advanced, warned):** copy to `/etc/systemd/system/<unit>` and edit.
- Save: verify the merged unit with `systemd-analyze verify` (errors inline; Save disabled on errors) → store the previous version in history (`/var/lib/lugh/tasks/history/<unit>/`, user units in `~/.local/state/lugh/tasks/history/`, with author and diff) → atomic move + daemon-reload → offer "Restart now".
- Revert any history entry in one click; "Reset to vendor" has `systemctl revert` semantics.
- Guardrails: warn before stopping, masking or editing critical units (journald, dbus, greetd, NetworkManager, `lugh-*`, the compositor service); masking `dbus` or `systemd-logind` is refused.

### D-Bus `space.lugh.Tasks1`
System bus; the user daemon offers the same interface on the session bus.
| Member | Notes / polkit |
|---|---|
| `Subscribe(as kinds, u interval_ms) → s token`, `Unsubscribe(s token)`, signal `Sample(s token, ay data)` | kinds: processes, apps, cpu, memory, gpu, disk, net, sensors, pressure |
| `ProcessDetails(u pid) → a{sv}` | env masked |
| `Signal(u pid, i signal)` | `space.lugh.tasks.signal-other` for others' processes |
| `SetPriority(u pid, i nice, u ioclass, u iolevel)`, `SetAffinity(u pid, au cpus)` | negative nice: `space.lugh.tasks.priority` |
| `UnitAction(s scope, s unit, s action)` | system units: `space.lugh.tasks.unit-control` |
| `GetUnitFile`, `VerifyUnit`, `SaveUnit`, `UnitHistory`, `RevertUnit`, `ResetUnitToVendor`, `CreateService` | system units: `space.lugh.tasks.unit-edit` (always asks) |
| `BootAnalysis() → a{sv}` | |
| `JournalQuery(a{sv} filter) → h fd` | JSON lines, optional follow; full system journal needs `adm`/`systemd-journal` or `space.lugh.tasks.journal-system` |

Other polkit defaults are `auth_admin_keep`. User units and own processes need no authorization. Shield actions call `space.lugh.Shield1.ProcessAction` ([shield](shield.md)).

### CLI
`lugh tasks top | apps | kill <pid|app-id> [--force] | units | unit <name> <action> | edit <unit> [--full] | history | revert | reset | boot | logs`.

## UX
Left rail of tabs; header with search, refresh-rate menu and pause; 1100×720 default, plus a compact mini mode. Loading shows skeleton rows for at most one tick; errors are inline in the affected card ("Couldn't read GPU usage: … Other metrics are unaffected."); admin-only rows carry a lock and prompt with a specific polkit message. Keys: Ctrl+1..7 tabs, type to filter, Delete end/stop (confirm for system units), Shift+Delete kill, Ctrl+E edit unit, Ctrl+L logs, Space pause, F5 refresh.

## Security & privacy
Env keys matching `*TOKEN*`, `*SECRET*`, `*PASSWORD*`, `*KEY*` are masked; revealing others' needs re-authentication. Unit edits are always auditable and reversible. Each privileged call is its own polkit action. No data leaves the machine.

## Testing
Parser fixtures for `/proc` and fdinfo from real kernels and drivers; delta encoding; timer schedule text; history store. VM: CPU hog detected within 2 ticks, End task kills its scope, edit → verify catches a bad directive → save → restart → revert, `dbus` mask refused. CI overhead benchmark for NFR-1. GPU matrix: i915/xe, amdgpu, NVIDIA proprietary, nouveau.

## Open questions
- eBPF per-app network needs `CAP_BPF` in the system daemon: acceptable for v1?
- TUI (`lugh tasks top`) before or after beta?
- Unit file highlighting: KSyntaxHighlighting (proposed) or our own.
