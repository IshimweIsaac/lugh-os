# Build & Release — Spec

> Status: **Draft** (Phase 0 parts implemented: ISO, debs, local repo, boot test, CI) · Owner phase: **0** (and every phase after it) · Related ADRs: ADR-002, ADR-003, ADR-005, ADR-006, ADR-007, ADR-022

## Purpose

How source becomes a signed ISO and signed apt packages: build entry points, packaging, the apt repo, versioning, channels, CI, boot and performance tests, and the release checklist.

## Requirements

| ID | Requirement |
|---|---|
| FR-1 | `make iso` on a clean checkout builds a bootable hybrid ISO (UEFI + BIOS) with live-build (ADR-002). |
| FR-2 | Every Lugh component builds into a `.deb` from `packaging/<pkg>/debian/`, without network during the build. |
| FR-3 | Packages publish to a signed apt repo with channels dev, beta, stable (ADR-003). |
| FR-4 | CI on every PR: lint, tests, package build; ISO build + QEMU boot test when packaging, `iso/` or branding change. |
| FR-5 | Performance harness on `main` fails on budget breaches. |
| FR-6 | Releases publish the ISO, `SHA256SUMS`, a detached signature, the package manifest and release notes. |
| FR-7 | `LughSetup.exe` (Phase 6) is built in CI and Authenticode-signed once a certificate exists. |
| NFR-1 | PR lint + tests ≤ 10 min; full ISO + boot tests ≤ 45 min. |
| NFR-2 | ISO ≤ 3.5 GB including the offline Standard pool. |
| NFR-3 | Same commit + same Debian snapshot → identical package manifests (bit-identical ISO is a stretch goal). |
| NFR-4 | Signing keys never sit unencrypted on shared machines; stable signing needs a human step. |

## Build entry points

`make help` lists every target. The main ones:

| Target | Does |
|---|---|
| `make debs` | Build all `.deb`s → `out/debs/` (`PKGS=…` for a subset) |
| `make repo` | Publish `out/debs/` to the signed local apt repo → `out/repo/` |
| `make iso` | debs + repo + live-build → `out/lugh-<VERSION>-amd64.iso` (+ `.sha256`) |
| `make check` | `cargo fmt --check`, clippy `-D warnings`, tests |
| `make shell`, `make greeter` | Build the cxx-qt binaries → `out/bin/` |
| `make run-uefi` / `run-uefi-sb` / `run-bios` | Boot the ISO in QEMU |
| `make test-boot[-uefi\|-uefi-sb\|-bios]` | Headless boot test → `out/boot-times.json` |
| `make test-desktop` | Boot to the desktop and drive it (login, launcher, lock, logout) |
| `make preview`, `shots`, `qml-check` | Shell QML preview, screenshots, headless QML load check |

Builds run in a trixie container (`scripts/build-env/`, driven by `scripts/lib/`), so results don't depend on the host. Host setup: [dev/setup](../dev/setup.md).

## live-build (`iso/`)

- `iso/auto/config`: the `lb config` call (trixie, amd64, all four archive areas, hybrid ISO, serial console for tests, Plymouth on).
- `iso/config/package-lists/`: package lists per area; profile contents in [system-base](system-base.md).
- `iso/config/archives/`: Lugh, Mozilla and backports sources, keys and pins.
- `iso/config/hooks/normal/`: branding, boot marker, desktop, first-boot hooks.
- `iso/config/includes.chroot/`, `bootloaders/`: live overrides and themed GRUB/ISOLINUX.

Planned: pin the Debian mirror to a `snapshot.debian.org` timestamp per release branch (NFR-3), and add an offline Standard pool to the ISO.

## Packaging

- Each package lives in `packaging/<pkg>/debian/`; `scripts/build-debs.sh` builds them.
- Rust: one cargo workspace, toolchain pinned in `rust-toolchain.toml`. Release builds use `--offline --frozen` with vendored crates. No `debcargo` (we don't package crates for Debian).
- QML apps: cxx-qt against Debian's Qt 6, QML precompiled with `qmlcachegen`.
- `lugh-branding` (Architecture: all): os-release, GRUB and Plymouth themes, icons.
- Profiles are meta-packages ([installer](installer.md) §Profiles); `lugh-desktop-minimal` exists today.
- Quality gates: `lintian` with no errors; `piuparts` install/remove on main (planned).

## Versioning

| Thing | Scheme | Example |
|---|---|---|
| Lugh release | `<major>.<minor>`; major follows Debian (Lugh 1 = Debian 13) | 1.0, 1.1 |
| Pre-release ISO | `0.<phase>[.<build>]` (`VERSION` file) | 0.1 |
| Components | SemVer; D-Bus APIs versioned in the name (`…1`) | `lugh-shell 0.4.2` |
| Debian version | `<semver>-<rev>~lugh1` | `0.4.2-1~lugh1` |

Codename theme: founder's choice, pending.

## Apt repo & channels

- aptly (`packaging/repo/aptly.conf`); `scripts/repo-publish.sh` publishes. Snapshots make promotion atomic.
- Suites: `lugh1-dev` (every merge to main), `lugh1-beta` (weekly after tests), `lugh1` (stable, manual), `lugh1-security` (urgent, may skip beta).
- Promotion moves the same snapshot dev → beta → stable after ≥ 7 days of beta with no blockers.
- Settings → About → Update channel rewrites `Suites:` in `lugh.sources` (admin).

## Signing

| Key | Use | Storage |
|---|---|---|
| Archive primary | certifies subkeys | offline, founder |
| dev/beta subkey | dev/beta metadata, nightly ISOs | CI secret `LUGH_REPO_GPG_KEY`, rotated yearly |
| stable subkey | stable metadata, release ISOs | hardware token, manual step |
| Authenticode | `LughSetup.exe` | HSM or token (Phase 6) |

Keys are Ed25519; local builds use a throwaway dev key ([dev/signing](../dev/signing.md)). Secure Boot uses Debian's signed chain, so Lugh holds no Secure Boot key.

## CI (GitHub Actions)

Today:

- `ci.yml` (every PR): cargo fmt, clippy, tests; cxx-qt hello build + qmllint; shellcheck.
- `iso.yml`: debs → repo → ISO → boot test in UEFI, UEFI + Secure Boot and BIOS → size check, job summary.

Planned: QML tests and D-Bus integration tests (`dbus-run-session`), lintian, markdown link check, `cargo deny`, nightly perf job, `release.yml` on `v*` tags (build, sign, checksum, draft release, aptly promotion). A self-hosted runner takes boot/perf jobs if hosted KVM is too slow.

## Boot tests

`scripts/test-boot.sh` boots the ISO headless with the serial console captured and waits for `LUGH-BOOT-OK` from `lugh-boot-marker.service`; boot times go to `out/boot-times.json`. `scripts/test-desktop.sh` drives the live desktop and saves screenshots to `out/vm-shots/`.

Planned:
- More markers: greeter-ready, session-ready (first shell frame), failed-units count (fail on > 0).
- Installer test: boot with `lugh.preset=` from a test preset onto a blank disk, reboot, expect session-ready; one preset per profile combination ([installer](installer.md)).
- openQA in Phase 7.

## Performance harness (planned)

| Metric | Budget |
|---|---|
| Boot to greeter (KVM, 4 vCPU, 4 GB) | calibrated against the 12 s NVMe target |
| Idle RAM 60 s after session-ready | [system-base](system-base.md) NFR-1 |
| Shell start to first frame | ≤ 400 ms |
| Compositor frame time, scripted scenes | p99 ≤ 144 Hz interval ([compositor](compositor.md)) |
| Settings, Store, Tasks cold start | ≤ 600 ms each |

Fail on a budget breach; warn on > 10 % regression from the 7-day median. Shell-specific measurements: [dev/shell-performance](../dev/shell-performance.md).

## Reproducibility

`SOURCE_DATE_EPOCH` from the commit, pinned Debian snapshot, pinned toolchain, vendored crates. Each ISO ships a package manifest and a buildinfo (commit, snapshot, toolchain). A weekly job rebuilds last week's tag and diffs the manifest.

## Release checklist

1. Phase exit checklist complete.
2. `main` green: lint, tests, boot and installer matrices, perf.
3. Version bumped; changelog from Conventional Commits.
4. Tag `vX.Y.Z` → release build.
5. Smoke test on ≥ 2 real machines (Intel, AMD; NVIDIA from Phase 3).
6. Sign `SHA256SUMS` with the stable key.
7. Promote the aptly snapshot.
8. Publish release notes in `docs/releases/` and update download links.
9. Watch 72 h; urgent fixes via `lugh1-security`.

## Security

Build containers hold no secrets; signing runs in a separate job with required reviewers. Third-party Actions are pinned by commit SHA. The ISO has no telemetry endpoints.

## Open questions

- Hosting for the apt repo and ISOs; mirrors or CDN.
- Codename theme.
- ARM64 before or after 1.0?
