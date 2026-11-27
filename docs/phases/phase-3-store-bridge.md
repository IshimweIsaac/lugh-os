# Phase 3 — Store + Bridge

> Status: **Draft** · Size: **XL** · Depends on: Phase 2 · Specs: [store](../specs/store.md), [bridge](../specs/bridge.md), [lughfile](../specs/lughfile.md), [installer](../specs/installer.md), [system-base](../specs/system-base.md) · Decisions: ADR-003, 009, 013, 015, 016, 018, 019

## Goal

One store for everything. **Lugh Store** searches, installs, updates and removes apps from apt, Flathub and Windows recipes, and search is Windows-aware: "Notepad++" or "Photoshop" shows the native app, Linux alternatives, or "Run the Windows version". Opening any `.exe`/`.msi` starts **Lugh Bridge**, which installs it into its own bottle (ADR-016); games run Proton through umu. One **update center** updates system, apps, firmware and runners after a Btrfs snapshot, with rollback from the boot menu. Lughfiles carry Store and Bridge apps, and the installer can restore a setup from a Lughfile git URL.

## Scope

**In:** `lugh-stored` + `lugh-store`; Windows-aware search with an alternatives map; `.exe`/`.msi`/`.lnk` handlers; `lugh-bridged` + `lugh-bridge` UI and CLI; Wine and umu runners in the Lugh repo; profiles Gaming, Apps, Legacy, Custom; recipe format v1 with a signed catalog and the first 12 recipes; `lugh-updated` with snapper and grub-btrfs rollback; Lughfile `[store]` and `[bridge]`; Calamares "Restore from my Lughfile"; Store and Bridge in the Standard, Gaming and Developer profiles.

**Out:** running installers in quarantine (Phase 4; shown disabled as "Coming in Shield"); community recipe site and ratings (Phase 7); paid apps. **Kernel-level anti-cheat games never run** under Wine/Proton; the Store says so instead of failing silently. Steam for Windows is never installed: native Steam + Proton is the path.

## Deliverables

| Deliverable | Path | Package |
|---|---|---|
| Store daemon (`space.lugh.Store1`) / UI | `crates/lugh-stored/`, `ui/store/` | `lugh-stored`, `lugh-store` |
| Alternatives map, curated content | `data/store/` | `lugh-store-data` |
| Bridge daemon + CLI (`space.lugh.Bridge1`) / UI | `crates/lugh-bridged/`, `ui/bridge/` | `lugh-bridge` |
| Official recipes | `recipes/` | signed index, not a .deb |
| Runners | `packaging/` | `lugh-wine-stable`, `lugh-wine-staging`, `umu-launcher` |
| Update daemon (`space.lugh.Update1`) | `crates/lugh-updated/` | `lugh-updated` |
| grub-btrfs (not in trixie) | `packaging/grub-btrfs/` | `grub-btrfs` |
| Calamares Lughfile module | `installer/` | `lugh-calamares-config` |

## Work

Ship in three milestones, each with its own ISO: **3a** apt + Flatpak Store, **3b** Bridge, **3c** updates and rollback.

1. **Store daemon (ADR-019):** one source trait over PackageKit (apt), libflatpak and Bridge. AppStream metadata merged by ID so one card lists every source; default source: verified Flathub for GUI apps, apt for system and CLI tools, recipes only for Windows-only apps; the user can override. Polkit for install, remove and repo-add. Details: [store spec](../specs/store.md).
2. **Windows-aware search:** `alternatives.toml` maps ~150 Windows app names to native apps, alternatives and recipes, each with a short note. Ranking: native exact match > alternatives > recipe. A missing recipe is stated, never a dead-end button.
3. **Store UI:** home (featured, categories, "Coming from Windows?", office suites per ADR-013), app page with source picker and permissions, Windows page with compatibility tier, Installed and Updates tabs; offline, empty, loading and error states.
4. **`.exe` handling:** `lugh-bridge --open` for the Windows MIME types. Known installer hash → its recipe; otherwise ask Game / App / Old program to pick the profile; non-PE files get a clear error.
5. **Runners:** WineHQ stable and staging side by side so bottles can pin a version; umu-launcher packaged; Proton, DXVK and VKD3D-Proton downloaded on demand with checksums; updates never change existing bottles unless the user opts in.
6. **Bridge daemon (ADR-016):** one prefix per bottle with a `bottle.toml` (runner, profile, overrides, verbs, launch entries, recipe). Every run in an `app-lugh-bridge-*` scope (ADR-015). Launcher entries with extracted icons, per-bottle file associations, backup/restore/clone, `winecfg`/`regedit`, logs. A games library that also lists native Steam and Heroic games. Details: [bridge spec](../specs/bridge.md).
7. **Recipes v1:** declarative steps only (`winetricks`, `run`, `dll_override`, `registry`, `env`, `copy`); no shell in official recipes. Catalog signed with minisign; every download sha256-checked; failures abort. First 12: Notepad++, 7-Zip, WinRAR, IrfanView, Epic, EA app, Ubisoft Connect, Battle.net, GOG Galaxy (Heroic suggested for Epic and GOG), a 32-bit legacy title, a .NET 4.8 sample, a DX12 demo.
8. **Updates and rollback (ADR-009):** apt, Flatpak, fwupd and opt-in runner updates; daily security downloads, weekly regular updates; snapper pre/post per apt transaction plus a named `lugh-update-<ts>` snapshot; grub-btrfs snapshot submenu; a banner in a booted snapshot with **Make this the current system** (`snapper rollback`, or a custom subvolume swap if it fails on the flat `@` layout; prototype first).
9. **Lughfile v2:** `[store]` apps and `[bridge]` bottles (recreated from recipes; full bottle backups optional). v1 migrates automatically. Calamares takes a git URL, clones it into the new home, and a first-boot service runs `lugh apply --yes` once network and session are up.

## Acceptance criteria

1. "vlc", "krita", "htop" each show one card with the right sources; apt and Flatpak install and remove with live progress.
2. "Notepad++" offers Kate and the Windows version; installing it creates a bottle and launcher, and the app opens and saves a file.
3. "Photoshop" shows alternatives and states no recipe works; "Valorant" says kernel anti-cheat is not supported.
4. An unknown `.exe` opens Bridge, asks its type, and runs in its own scope (visible in Tasks).
5. Two Apps-profile recipes get separate prefixes; breaking one leaves the other working.
6. All 12 recipes install and launch at their declared tier or better; bad checksum and bad signature abort (fixtures).
7. The games library launches Bridge and native Steam games.
8. The update center applies apt, Flatpak and fwupd updates after a `lugh-update-*` snapshot.
9. After a deliberately broken update, the pre-update snapshot boots from GRUB and **Make this the current system** gives a healthy system after reboot.
10. A fresh install with "Restore from my Lughfile" recreates apps and recipe bottles at first boot without manual steps.
11. Minimal still installs without Store or Bridge, and adding them from Settings works.

## Testing

- Unit: source merge and ranking, alternatives matching, recipe validation, minisign and sha256, `bottle.toml` round-trip, Lughfile migration, update planning.
- QEMU integration: Store installs over `busctl`; headless Bridge installs of 7-Zip and Notepad++ under nested cage; broken-update rollback; Calamares restore from a local fixture repo.
- Recipe CI: nightly for Apps/Legacy recipes, weekly on a GPU runner for Gaming; failures open issues.
- Manual: DX11 and DX12 titles via Proton on Intel, AMD and NVIDIA; controllers; offline Store; rollback with LUKS on real hardware; a Windows user installs three familiar apps unaided.

## Performance budget

| Metric | Budget |
|---|---|
| Store cold start → home (cached catalog) | ≤ 800 ms |
| Store search (local index) | ≤ 100 ms |
| Store/Bridge/Update daemons | exit after 60 s idle; ≤ 40 MB RSS active (excl. PackageKit) |
| Bottle creation (Apps, runners cached) | ≤ 30 s |
| Game launch overhead vs plain `umu-run` | ≤ 1 s |
| Idle session RAM (Standard) | ≤ 800 MB |

## Risks

| Risk | Mitigation |
|---|---|
| Recipes rot as vendors change installers | pinned URLs + sha256, nightly recipe CI, honest tiers |
| Game launchers break under Wine | Proton via umu with protonfixes; recommend Heroic or Steam where better |
| WineHQ packaging burden | mirror upstream builds, pin versions, side-by-side installs |
| PackageKit/aptcc quirks (debconf, held packages) | non-interactive defaults; clear errors; guided terminal fallback |
| `snapper rollback` on a flat layout | prototype early; custom rollback path; tested in CI |
| Vendor installers as supply-chain risk; legal limits | signed catalog, sha256, no shell steps; never rehost vendor binaries |
| Scope too large | milestones 3a/3b/3c |

## Exit checklist

Global definition of done ([ROADMAP](../ROADMAP.md)), plus: `Store1`, `Bridge1` and `Update1` documented with CLIs and polkit policies; store, bridge, lughfile, installer and system-base specs updated; ADRs for the rollback mechanism and Proton source; `docs/releases/phase-3.md` with the anti-cheat limitation and recipe tiers.
