# Lugh Store — Spec

> Status: **Draft** · Owner phase: **3** · Related ADRs: ADR-003, ADR-007, ADR-009, ADR-011, ADR-013, ADR-016, ADR-018, ADR-019

## Purpose

One place to find, install, update and remove software from apt (Debian + Lugh), Flathub, or Windows apps via [Bridge](bridge.md). A Windows user never has to know the source; a Linux user can always see and pick it.

- **UI:** `lugh-store` (QML + Rust/cxx-qt)
- **Daemon:** `lugh-stored`, system bus `space.lugh.Store1`; also hosts the Update Center backend `space.lugh.Update1` ([system-base](system-base.md) §Updates).

## Requirements

| ID | Requirement |
|---|---|
| FR-1 | Pages: Home (featured, collections), Categories, Search, Installed, Updates, Windows apps. |
| FR-2 | Sources: apt via PackageKit, Flatpak via libflatpak, Bridge via `lugh-bridged` (ADR-019). |
| FR-3 | An app in several sources is one listing with a recommended source and a Source picker. |
| FR-4 | Windows-aware search through `alternatives.toml`. |
| FR-5 | `.exe` / `.msi` / `.lnk` open the "Run Windows app" flow. |
| FR-6 | Visible job queue: parallel downloads, serialized commits per backend, cancel before commit. |
| FR-7 | Update Center: apt + Flatpak + fwupd + Bridge runners/recipes; Btrfs snapshot before system updates, with rollback. |
| FR-8 | App page: screenshots, description, source, size, version, license, developer, Flatpak permissions or apt dependencies, Bridge rating. |
| FR-9 | Local `.deb` / `.flatpakref` install through the Store with a source warning. |
| FR-10 | Installs and removals are recorded in the Lughfile via `lugh-configd` (unless disabled). |
| FR-11 | Offline: cached catalog browsable, installs disabled with the reason, queued updates resume online. |
| FR-12 | Ratings & reviews: post-beta. |
| NFR-1 | Window visible ≤ 600 ms cold; home from cache, refresh in background. |
| NFR-2 | Local search ≤ 100 ms per keystroke (pre-built index). |
| NFR-3 | `lugh-stored` exits after 120 s idle. No resident updater; checks run from `lugh-update-check.timer` (daily, randomized). |
| NFR-4 | No recommends pulled in ([system-base](system-base.md)). |
| NFR-5 | Accessible names on cards, keyboard grids, AA contrast, screenshot alt text from AppStream captions. |

## Architecture

```
lugh-store (user) ──system bus──▶ lugh-stored (root, activated)
                                    ├─ PackageKit (apt) + AppStream
                                    ├─ libflatpak (system installation) + Flathub AppStream
                                    ├─ recipe catalog (from lugh-bridged)
                                    ├─ search index (/var/cache/lugh/store/)
                                    ├─ snapper (pre/post snapshots)
                                    └─ lugh-configd (record installs)
lugh-updated (root, timer + on demand): apt / flatpak / fwupd / bridge update discovery
```

- Flatpaks install system-wide by default; "Install for me only" in Advanced.
- Bridge installs are per user: the UI calls the user's `lugh-bridged` directly; `lugh-stored` only aggregates the catalog.
- Catalog: AppStream (Debian dep11, Lugh repo, Flathub) merged by AppStream ID. Curated data (featured, collections, source overrides, `alternatives.toml`) ships in the signed `lugh-store-data` package.

## Source priority (first match wins)

1. The user's per-app override.
2. Lugh repo package.
3. Flathub verified, if Debian is more than one major version behind or the app is on the curated fast-moving list (browsers other than Firefox, chat apps, OBS…).
4. Debian package.
5. Flathub unverified, labelled "Community package".
6. Bridge recipe, only when no native version exists or the user picks "Windows version".

Firefox always comes from Mozilla's apt repo (ADR-011). Preferences offer "Prefer Flatpak" / "Prefer system packages".

## `alternatives.toml`

Each `[[app]]` maps a Windows name and aliases to `native` (AppStream IDs), `alternatives` (ID or web link, each with a one-line `why`) and an optional `bridge = { recipe, rating, note }`. A matched search shows a **"Coming from Windows?"** card first: native version → alternatives → "Run the Windows version" with its rating.

## Windows file handler

`lugh-store --open-windows-file <path>` handles `application/x-ms-dos-executable`, `application/x-msi`, `application/x-ms-shortcut`:

1. Hash the file and read PE metadata in a sandboxed helper (no network, read-only).
2. Recipe match → "We have a tested setup for X → Install".
3. Native version or alternative → offered first, with "Run the Windows version anyway".
4. Otherwise Bridge's generic flow ([bridge](bridge.md) §`.exe` handler).
5. Files marked `user.lugh.quarantine` ([shield](shield.md)) default to **Run in Quarantine**.

Default apps setting: Store/Bridge (default) / Ask / Off. Without Bridge (Minimal) the handler offers to install it.

## Jobs

`Job { id, kind: install|remove|update|repair, source, target, state: queued|downloading|installing|done|failed|cancelled, progress, bytes }`. A Bridge install never blocks apt. Failures show a plain cause, Details (backend log) and a recovery action (retry, PackageKit `RepairSystem`, free space).

## Update Center

- Sections: System (apt), Apps (apt desktop + Flatpak), Firmware (fwupd), Windows runtimes (runners, DXVK/VKD3D, recipe catalog).
- System updates run between snapper pre/post snapshots labelled "Before update <date>". Kernel/Mesa updates ask to restart.
- Rollback: "Undo last system update" → `snapper undochange`, or boot a previous snapshot via grub-btrfs ([system-base](system-base.md) §Snapshots).
- Policy: security updates automatic (unattended-upgrades, on); others notify; Flatpak auto-update on; firmware manual; nothing downloads on metered connections.

## D-Bus

`space.lugh.Store1` (`/space/lugh/Store1`):

| Member | Notes |
|---|---|
| `Search(s query, a{sv} flags) → aa{sv}` | id, name, summary, icon, sources, recommended_source, windows_card |
| `GetApp(s) → a{sv}` / `ListInstalled() → aa{sv}` | |
| `Install(s id, s source, a{sv}) → o job` | polkit `space.lugh.store.install` |
| `Remove(s id, s source, a{sv}) → o job` | polkit `space.lugh.store.remove` |
| `OpenWindowsFile(s path) → a{sv}` | match + suggested actions |
| `RefreshCatalog()` / `SetSourceOverride(s id, s source)` | |
| signals `JobChanged(o, s, d)`, `CatalogUpdated()` | jobs at `/space/lugh/Store1/jobs/N` with `Cancel()` |

`space.lugh.Update1`: `Check() → aa{sv}`, `Apply(as ids, a{sv}) → o job`, `ListSnapshots() → aa{sv}`, `Rollback(u)`; signal `UpdatesAvailable(u count, b security)`.

polkit:

| Action | Default |
|---|---|
| `space.lugh.store.install` / `.remove` | auth_admin_keep |
| `space.lugh.store.install-local-deb` | auth_admin |
| `space.lugh.update.apply` | auth_admin_keep (security auto-updates need no prompt) |
| `space.lugh.update.rollback` | auth_admin |

User Flatpak and Bridge installs need no admin. Each install/remove calls `space.lugh.Config1.Record({kind, id, action})`; the Lughfile keeps intent (ID + source), not versions.

## CLI

```
lugh store search|info|install|remove|list [--source flatpak|apt]
lugh update [apply [--all|--security] | rollback [--list]]
```

## UX

- App page primary button follows state: Install → progress + Cancel → Open / Remove. Source chip ("Flathub · verified", "Lugh", "Debian", "Windows (Bridge) · Gold").
- Queue in a bottom drawer with a sidebar badge.
- States: skeleton loading; empty search suggests another name or opening the `.exe`; offline banner; errors name the cause and the fix ("needs 120 MB, 40 MB free"); "Everything is up to date · last checked …".
- Keys: Ctrl+F (or just type) search, Ctrl+1–4 pages, Enter primary action, Ctrl+Q quits (jobs continue in the daemon).

## Security & privacy

Signed apt repos and Flathub only; local `.deb` needs admin and warns. Recipe catalog signed and downloads hash-pinned. Search is local and catalogs are fetched whole, so no server sees queries. No install analytics.

## Testing

- Unit: source priority resolver (table-driven), alternatives matching, job state machine.
- VM: install/remove one apt app, one Flatpak, one Bridge recipe; update creates snapshots (`snapper list`); rollback; offline behaviour.
- UI: light/dark screenshots, accessibility tree, search latency on a 10k-app catalog.

## Open questions

- Hosting for `lugh-store-data` (tied to the domain decision).
- Default to "Prefer Flatpak" for Windows switchers?
- Paid apps: show upstream donation links only (proposed).
