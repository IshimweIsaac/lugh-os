# Phase 6 — Windows Setup (`LughSetup.exe`)

> Status: **Draft** · Size: **L** · Depends on: Phase 1 (installer), Phase 3 (stable ISO, Lughfile restore); R&D may start earlier · Specs: [windows-setup](../specs/windows-setup.md), [installer](../specs/installer.md), [system-base](../specs/system-base.md) · Decisions: ADR-006, 008, 009

## Goal

A Windows user runs `LughSetup.exe`, clicks **Install Lugh**, picks how much space to give it, and the PC reboots into an unattended install that ends in a working dual boot (GRUB offers Lugh and Windows). No USB stick, no firmware menus, no manual partitioning. Advanced users can set sizes, replace Windows, or write a USB stick instead.

## Scope

**In:** a signed Windows app (Rust + QML, ADR-006) for Windows 10 22H2 and 11 on x64; pre-flight checks; verified download or local ISO; shrink C:, temporary installer partition, boot files in `\EFI\lugh\`, one-time boot entry; unattended Calamares preset; first-boot cleanup; **Remove Lugh** from Windows; Advanced mode; no telemetry from Setup, ever.

**Out:** legacy BIOS/MBR (refused, USB route offered); ARM64; automatic install to a second disk (Advanced only); migrating Windows files and settings.

## Express flow

Welcome → checks (with offered fixes) → space slider (default 64 GB or 30 % of free space, min 40 GB) → profile, user, password, optional Lughfile URL → summary with BitLocker recovery-key confirmation → download/verify → prepare disk → reboot → unattended install → Lugh first boot.

## Deliverables

| Deliverable | Path | Artifact |
|---|---|---|
| Setup app and disk/boot engine | `windows-setup/` | `LughSetup.exe` (signed) |
| Remove-Lugh tool | `windows-setup/` | `LughRemove.exe` or a Setup mode |
| Answers preset schema + Calamares preset module | `installer/` | `lugh-calamares-config` |
| First-boot cleanup service, GRUB dual-boot config | `packaging/` | `lugh-installer-firstboot`, `lugh-branding` |
| Signing and release pipeline | `.github/workflows/` | CI |

## Work

Engine details, the answers schema and the exact Windows APIs: [windows-setup spec](../specs/windows-setup.md).

1. **Pre-flight checks:** UEFI (legacy refused); Secure Boot state (on or off both fine, Debian's signed shim is used); BitLocker (recovery-key confirmation, suspend for two reboots); Fast Startup and hibernation (one-click off); real shrink limit with cleanup guidance; Windows version and S-mode; AC power; pending updates; disk health; Intel RST/VMD RAID mode (refused with a guide).
2. **Image:** resumable HTTPS download; SHA256 against a signed manifest with a pinned key before any disk change; same check for a local ISO; cache removed after success.
3. **Disk preparation:** restore point and a written journal of every planned step; shrink C: through the Storage Management API; a ~6 GB FAT32 `LUGH-SETUP` partition holding the ISO contents and `lugh-answers.toml`; the rest left unallocated for Calamares; shim + GRUB chainloader in `\EFI\lugh\` (never touch `\EFI\Microsoft\`); one-time `bcdedit` boot entry, Windows stays default; every step undoable from the journal.
4. **Unattended install:** answers hold the target region, profile, locale, keyboard, timezone, user, a yescrypt password hash (never plaintext), optional Lughfile URL, encryption and dual-boot flag; the file is deleted once read; the preset module skips all pages and shows one progress screen; Btrfs (optional LUKS) only in the unallocated region; GRUB with os-prober, entry named "Windows", 5 s timeout; on failure, logs are kept, Windows boots next, and Setup shows them.
5. **First boot:** delete `LUGH-SETUP`, grow the root when adjacent, a one-shot Windows task removes the leftover BCD entry, a notification says Windows is still in the boot menu.
6. **Remove Lugh:** delete Lugh partitions, extend C:, remove `\EFI\lugh\` and boot entries, restore Windows Boot Manager first; confirm when a Lugh partition holds user data.
7. **Advanced:** manual sizes, separate `/home`, Btrfs or ext4, LUKS, second disk; **Replace Windows** behind typing the disk name and a hold-to-confirm; write a USB stick with read-back verification; boot the live session to try.
8. **App and release:** LughUI, keyboard and screen-reader accessible; runs elevated with an up-front explanation; Authenticode-signed and timestamped; single file ≤ 40 MB; localised in en, rw, fr, sw from day one.

## Acceptance criteria

1. Windows 11 with BitLocker, Secure Boot and Fast Startup on: Setup detects all three, fixes Fast Startup with consent, and finishes a dual boot with no BitLocker recovery prompt afterwards.
2. **Install** → Lugh desktop in ≤ 20 min on NVMe with 100 Mbps (≤ 12 min with a local ISO).
3. GRUB shows "Lugh" and "Windows"; Windows works normally with BitLocker resumed.
4. After first boot the installer partition is gone and its space belongs to Lugh.
5. Power loss during "Prepare disk" still leaves a bootable Windows; Setup offers resume or undo.
6. A failed unattended install returns to Windows with logs; Windows is untouched.
7. **Remove Lugh** restores the partition size and boot order and leaves no `\EFI\lugh\`.
8. A tampered ISO is rejected before any disk change.
9. Legacy BIOS, RST RAID, S-mode, ARM64 and unhealthy disks are refused with a specific reason and next step.
10. Setup only contacts the release mirrors (packet capture).

## Testing

- CI Windows VMs (OVMF + swtpm for TPM and Secure Boot): Windows 10 and 11, BitLocker and Fast Startup on/off, full Express flow through UI Automation.
- Fault injection at every journal step: Windows must still boot and rollback must succeed.
- Answers round trip: generate → Calamares → QEMU install → assert profile, user, locale, timezone.
- Unit: checks with mocked WMI, size rules, BCD command builder, journal ordering, no plaintext password serialised.
- Manual: Dell, HP, Lenovo, ASUS and one MSI/Gigabyte desktop; firmware that ignores `bootsequence`; a Windows update after install; SmartScreen; Narrator/NVDA.

## Performance budget

| Metric | Budget |
|---|---|
| Cold start → first screen | ≤ 2 s |
| Pre-flight checks | ≤ 10 s |
| Disk preparation on SSD | ≤ 4 min |
| Unattended install, Standard, local media, NVMe | ≤ 8 min |
| Binary size / memory | ≤ 40 MB / ≤ 250 MB |

## Risks

| Risk | Mitigation |
|---|---|
| Firmware ignores `bootsequence` | detect at next Windows logon; set Lugh first in `bootorder` temporarily; last resort a per-vendor boot-menu key guide |
| BitLocker recovery prompt | mandatory key confirmation, suspend for two reboots, never touch `\EFI\Microsoft\`, test TPM-only and TPM+PIN |
| Unmovable NTFS files limit the shrink | show the real limit, guide cleanup, offer a second disk |
| Windows updates put its boot manager first | Lugh re-asserts order on boot; document the boot-menu key |
| Partitioning bug loses data | journal + rollback, restore point, fault-injection CI, beta channel first; Express never deletes partitions |
| SmartScreen flags a new binary | EV certificate, stable publisher name, submit to Microsoft |
| Custom kernels under Secure Boot | Setup only uses Debian-signed shim, GRUB and kernel |

## Exit checklist

Global definition of done ([ROADMAP](../ROADMAP.md)), plus: criteria pass in the VM matrix and on four real OEM machines; fault-injection suite green; signed binary, manifest and checksums published; engine and preset formats in the spec; ADRs for the signing provider and mirror host; `docs/releases/phase-6.md` written.
