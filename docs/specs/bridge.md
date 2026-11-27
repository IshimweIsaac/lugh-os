# Lugh Bridge (Windows apps & games) — Spec

> Status: **Draft** · Owner phase: **3** · Related ADRs: ADR-003, ADR-007, ADR-015, ADR-016, ADR-017, ADR-018, ADR-019

## Purpose

Double-click an `.exe` and it runs; installs show up in the launcher like native apps; fixing one app never breaks another.

- **Daemon:** `lugh-bridged` (user, session bus `space.lugh.Bridge1`)
- **UI:** `lugh-bridge` (bottles, library, recipes), plus hooks in the [Store](store.md) and [Shield](shield.md)
- **CLI:** `lugh bridge …`
- Not installed in the Minimal profile.

## Requirements

| ID | Requirement |
|---|---|
| FR-1 | One bottle per app or launcher by default (ADR-016); advanced users may share a bottle. |
| FR-2 | Runners: Wine (stable + staging, from the Lugh repo) and Proton via umu-launcher (Proton-GE, Valve Proton); DXVK, VKD3D-Proton, DXVK-NVAPI. Shared once, not per bottle. |
| FR-3 | Profiles Gaming, Apps, Legacy, Custom (§Profiles). |
| FR-4 | Recipes: declarative installs from a signed official catalog, plus local recipes. |
| FR-5 | `.exe` / `.msi` handler flow shared with the Store. |
| FR-6 | Desktop integration: launcher entries with icons, file associations, tray (SNI), uninstall. |
| FR-7 | Library: games from Bridge bottles, native Steam (listing only) and Heroic. |
| FR-8 | Per-bottle tools: run `.exe`, winecfg, regedit, open C:, kill, logs, change runner, snapshot/restore. |
| FR-9 | Backup/restore bottles (tar.zst); bottle manifests go in the [Lughfile](lughfile.md). |
| FR-10 | Per-recipe compatibility rating (Platinum…Broken) and known issues. |
| FR-11 | Any bottle or `.exe` can run in Quarantine (Shield). |
| NFR-1 | New empty Apps bottle ready in ≤ 10 s with runtimes cached. |
| NFR-2 | No overhead beyond Wine/Proton; Gaming uses GameMode, fsync and direct scanout. |
| NFR-3 | Bottles are self-describing (`bottle.toml` + prefix) and stay runnable without Lugh: the manifest records the plain runner command. |
| NFR-4 | Recipe runs are deterministic, logged and resumable. |

## Layout

```
~/.local/share/lugh/bridge/
├── bottles/<id>/      bottle.toml, prefix/ (WINEPREFIX), logs/, snapshots/
├── runners/           wine-*, proton-ge-*, umu/ (+ Steam Linux Runtime)
├── components/        dxvk, vkd3d-proton, dxvk-nvapi, mono, gecko
├── recipes/           cached catalog + local/
└── cache/             downloaded installers, hash-addressed
```

`bottle.toml` (schema 1) holds: name, id, profile, runner, arch, windows_version, recipe id+version, `[env]`, `[dll_overrides]`, one `[[app]]` per app (name, exe, icon, mime, desktop_entry) and `[run_without_lugh] command`.

## Profiles

| Setting | Gaming | Apps | Legacy |
|---|---|---|---|
| Runner | Proton-GE via `umu-run` | Wine stable | Wine stable |
| Arch / winver | win64 / win10 | win64 / win10 | win32 / winxp–win7 |
| DXVK / VKD3D | on / on | on / off | off (WineD3D) |
| DXVK-NVAPI | on for NVIDIA | off | off |
| Sync | fsync (esync fallback, NTsync when available) | esync | none |
| GameMode | on | off | off |
| winetricks | none | corefonts, vcrun2022 | corefonts, vcrun6, mfc42 |

Custom exposes every setting. All use `WINEDEBUG=-all` and PipeWire audio. Default runner versions are pinned per Lugh release and updated through the Update Center; recipes may pin a runner.

## Recipes

- TOML, versioned. Fields: id, name, version, rating, category (app/launcher), alternatives (native apps the Store shows first), known_issues, `[bottle]` (profile, runner, umu_game_id), `[[download]]` (url + sha256), `[[step]]` (winetricks, install, registry, restricted `run`), `[[app]]`, `[uninstall]`.
- `run` steps execute inside the bottle only (Wine commands, winetricks), never host shell commands.
- `sha256 = "skip"` is allowed only in the signed catalog and only with an `authenticode_signer` (for launchers whose vendor rotates the binary).
- **Catalog:** git repo `lugh/recipes`; PRs are installed headlessly in a VM in CI (launch smoke test + screenshot), reviewed, and released as a minisign-signed (Ed25519) tarball.
- **Local recipes** are unsigned: warning, and install defaults to Quarantine.

## `.exe` handler flow

The Store's Windows file handler calls `Bridge1.Inspect(path)`:

1. Inspect (sandboxed): PE arch/subsystem, version info, Authenticode signer, installer type (NSIS, Inno, InstallShield, MSI, Squirrel, or portable).
2. Match a recipe by product, signer and hash; offer it if found.
3. No recipe:
   - Installer → suggest a profile (Gaming for known launchers or DX11/12 imports, Legacy for old 32/16-bit, else Apps) → new bottle → run installer → offer launcher entries for new Start Menu `.lnk` files.
   - Portable → "Run once" (temporary bottle) or "Add as app" (copied into a new bottle).
4. Files with a quarantine mark get **Run in Quarantine** as the primary action.
5. One sheet shows product, bottle, profile, and an Advanced expander (runner, arch).

## Launchers & games

| Store | Approach |
|---|---|
| Steam | Native Linux Steam with Proton; Bridge only lists its games and opens `steam://` |
| Epic, GOG, Amazon | Heroic (Flatpak) recommended; Bridge recipes as fallback |
| EA, Ubisoft, Battle.net, Rockstar | Bridge recipes, one Gaming bottle each |
| Standalone installers | `.exe` flow, Gaming profile |

The library scans launcher bottles with per-provider plugins plus Steam and Heroic data; cards show art, source, last played and Play.

## Integration

- `.desktop` files `lugh-bridge-<bottle>-<app>.desktop` with `Exec=lugh bridge run <bottle> <app>`, PE-extracted icon, and `StartupWMClass` for dock grouping.
- Each launch runs in scope `app-lugh-bridge-<bottle>-<id>.scope` (ADR-015): one app in Tasks; End task kills the wineserver tree.
- File associations come from the manifest's `mime`, approved by the user.
- `lugh bridge remove` optionally runs the uninstaller, then deletes the bottle, entries and associations.
- Snapshots are taken before runner changes and recipe updates. The Lughfile stores manifests only (recipe + profile, or a custom `bridge/<bottle>.toml`); apply re-runs recipes. Game data is not included.

## D-Bus `space.lugh.Bridge1` (`/space/lugh/Bridge1`)

| Member | Notes |
|---|---|
| `Inspect(s path) → a{sv}` | PE info, installer type, recipe match, suggested profile |
| `CatalogSearch(s) → aa{sv}` | used by the Store |
| `InstallRecipe(s id, a{sv}) → o job` | options: bottle name, runner, quarantine |
| `CreateBottle(s name, s profile, a{sv}) → s` | |
| `RunInBottle(s bottle, s target, as args, a{sv}) → o` | target = app name or path |
| `ListBottles` / `GetBottle` / `UpdateBottle` / `RemoveBottle` | |
| `ListLibrary() → aa{sv}` | |
| `ListRunners` / `InstallRunner(s) → o job` | |
| `Backup(s id, s path)` / `Restore(s path) → o job` | |
| signals `JobChanged(o, s state, d progress, s msg)`, `LibraryChanged()` | |

User-scoped, no polkit. Runner packages install through the Store (`space.lugh.store.install`).

## CLI

```
lugh bridge inspect|install|run|new|list|config|tricks|remove …
lugh bridge winecfg|regedit|explorer|kill <bottle>
lugh bridge backup|restore <bottle>
lugh bridge runners [list|install|remove]
lugh bridge recipe new|lint|test <file.toml>
```

## UX

- Home: "Install a Windows app" (catalog search or Choose .exe…), Library, Bottles.
- Bottle page: apps, runner/profile chips, toggles (DXVK, GameMode, MangoHud), tools, snapshots, logs, danger zone.
- Install progress: Download → Prepare bottle → Install runtimes → Run installer → Create shortcuts, with live log and Cancel.
- Errors name the cause and offer fixes (e.g. MSI 1603 → Try Legacy profile / View log). Broken-rated apps warn before install.
- Keys: Ctrl+N new bottle, Ctrl+O open .exe, Ctrl+F search.

## Known limits (shown in-app on affected recipes)

Kernel anti-cheat games do not work (vendor decision). Kernel-driver DRM, driver-dependent apps (dongles, VPNs, antivirus) cannot work. Adobe CC and Microsoft 365 desktop work poorly; the Store suggests alternatives first. New DX12 titles depend on VKD3D-Proton and the GPU driver.

## Security & privacy

- Wine is not a sandbox. New bottles drop the `Z:` → `/` mapping and map only the XDG user folders (plus game library paths for Gaming). Real isolation is Run in Quarantine.
- Signed catalog, hash-pinned downloads, Authenticode checks for launchers.
- No telemetry; compatibility reports are sent only on explicit Report, with the payload shown.

## Testing

- Nightly recipe CI in a VM with launch smoke test and rating regression alerts.
- Unit: PE inspector fixtures, profile suggestion, manifest round-trip, library providers.
- Integration: `.exe` → bottle → launcher entry → launch → one app in Tasks → remove leaves nothing.
- Gaming performance within ±3% of plain Proton under Steam on reference hardware.

## Open questions

- Mirror Proton-GE in the Lugh repo (proposed) or fetch upstream on demand?
- umu for Apps bottles too, or plain Wine?
- SteamGridDB art: opt-in only (proposed)?
