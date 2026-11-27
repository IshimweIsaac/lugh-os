# Phase 0 — Foundation

> Status: **Implemented** (gate passed locally 2026-11-09; CI not yet run) · Size: **S** · Specs: [system-base](../specs/system-base.md), [build-and-release](../specs/build-and-release.md) · Decisions: ADR-001, 002, 003, 009, 011, 021 · Release note: [releases/phase-0](../releases/phase-0.md)

## Goal

`make iso` on a clean checkout gives a branded, bootable Lugh live ISO (Debian 13 trixie) that boots in QEMU under UEFI, UEFI with Secure Boot and legacy BIOS to a console login that says "Lugh". CI builds it and proves it boots. No desktop yet: this phase is the factory every later phase uses.

## What shipped

- Repo skeleton, `LICENSE` (GPL-3.0-or-later, pending ADR-022), CONTRIBUTING, Rust workspace with `lugh-common`, and the `ui/hello` cxx-qt smoke app (not shipped).
- live-build config in `iso/`: trixie `main contrib non-free non-free-firmware`, backports enabled, Mozilla's repo pinned to 1000 (ADR-011), base/firmware/network/audio/storage package lists, live user `lugh`.
- `branding/` and the `lugh-branding` package: os-release, issue/motd, GRUB and Plymouth themes, logo and icons.
- apt repo scaffold (`packaging/repo/`, `scripts/repo-publish.sh`), Ed25519 signing; procedure in [signing.md](../dev/signing.md).
- Build container (`scripts/build-env/`), Make targets (`iso`, `debs`, `repo`, `check`, `hello`, `run-*`, `test-boot*`, `clean`), QEMU scripts, and CI workflows in `.github/workflows/`.
- Planned Btrfs layout: [btrfs-layout.md](../dev/btrfs-layout.md).

## Acceptance criteria

1. `make iso` produces `out/lugh-0.0-amd64.iso` and its `.sha256`.
2. Boots to a console login under UEFI, UEFI + Secure Boot (Microsoft keys) and BIOS; `make test-boot` checks the serial marker `LUGH-BOOT-OK`.
3. GRUB and Plymouth show Lugh branding; `/etc/os-release` says `NAME="Lugh"`, `ID=lugh`, `ID_LIKE=debian`.
4. Firefox comes from packages.mozilla.org; NetworkManager, PipeWire, `mkfs.btrfs`, `snapper` and `cryptsetup` are present.
5. The local apt repo is signed and the ISO installs `lugh-branding` from it.
6. CI builds the ISO, the hello app, and passes the boot test in all three modes.

Budgets: ISO ≤ 1.2 GB, boot to console (UEFI + KVM) ≤ 25 s, CI build (warm) ≤ 20 min. Measured numbers, per-criterion results and open follow-ups are in the [release note](../releases/phase-0.md).

## Open

- Criterion 6: CI has never run on GitHub.
- Manual checks on real hardware (USB boot, Wi-Fi, GRUB theme at 1080p/4K).
