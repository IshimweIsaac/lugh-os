# Windows Setup (`LughSetup.exe`) — Spec

> Status: **Draft** (not started; `windows-setup/` is a placeholder) · Owner phase: **6** (R&D can start after Phase 1) · Related ADRs: ADR-006, ADR-008, ADR-009, ADR-022

## Purpose

A Windows app that installs Lugh next to (or instead of) Windows with no USB stick, no firmware menus and no partition editor. It prepares the disk from inside Windows, hands off to the [unattended installer](installer.md), and the PC restarts into Lugh.

## Requirements

| ID | Requirement |
|---|---|
| FR-1 | Windows 10 22H2 and 11 x64, elevated (`requireAdministrator`). |
| FR-2 | Pre-flight checks pass or are explained and resolved with consent before any change. |
| FR-3 | Shrink C: only through the Windows Storage Management API, never raw NTFS writes. |
| FR-4 | Create a temporary FAT32 **LUGH-SETUP** partition (live system + preset); leave the Lugh target unallocated. |
| FR-5 | One-time UEFI boot entry for the next restart only. |
| FR-6 | Write the preset ([installer](installer.md) §Unattended preset) with a password **hash**. |
| FR-7 | At first boot Lugh deletes LUGH-SETUP, grows into it, and removes the setup boot entry. |
| FR-8 | Every pre-restart step is reversible (Undo); an installer failure leaves Windows untouched and returns to it with a clear message. |
| FR-9 | Advanced: pick disk and size, use a local ISO, replace Windows, write a USB, or just download. |
| FR-10 | Resumable downloads, verified (SHA-256 + Lugh signature) before use. |
| NFR-1 | Install click → restart prompt ≤ 10 min at 50 Mbit/s, ≤ 2 min with a local ISO. |
| NFR-2 | Bundle ≤ 40 MB. |
| NFR-3 | Refuse rather than guess (unknown layouts, RAID, dynamic disks, Storage Spaces). |
| NFR-4 | Narrator, keyboard, AA contrast, Windows text scaling. |
| NFR-5 | Localized like the installer. |

## Technology

Rust core + Qt 6/QML via cxx-qt (ADR-006), Qt DLLs bundled. Windows APIs via the `windows` crate: Storage WMI (`MSFT_Disk`, `MSFT_Partition` `GetSupportedSize`/`Resize`/`CreatePartition`, `MSFT_Volume.Format`), `Win32_EncryptableVolume` (BitLocker), `GetFirmwareType`, `GetSystemPowerStatus`, registry, and `bcdedit.exe` by full path with checked exit codes.

## Pipeline

```
Checks → Plan → Consent → (journal starts)
 1 BitLocker: back up key, suspend (RebootCount=2)
 2 Fast Startup / hibernation off
 3 Download + verify image (or verify local ISO)
 4 Shrink C:              undo: extend C: back
 5 Create LUGH-SETUP      undo: delete it
 6 Copy live files + preset.toml
 7 Boot files to ESP \EFI\lugh-setup\
 8 BCD firmware entry + one-time BootNext
→ Restart → unattended install → first-boot cleanup
```

Each done step is appended, with its undo action, to `C:\ProgramData\LughSetup\journal.json` (keyed by `session_id`). Undo replays them in reverse.

## Checks

| Check | Outcome |
|---|---|
| UEFI firmware, GPT system disk | Otherwise block the one-click path; offer bootable USB |
| Shrinkable space on C: | ≥ 25 GB (40 recommended) + LUGH-SETUP size, else explain what to free |
| BitLocker / Device Encryption | Key backup screen, then suspend protectors for 2 reboots |
| Fast Startup / hibernation | Turned off with consent, restored on undo |
| Pending Windows Update restart | Ask to restart first |
| Intel RST/VMD RAID mode | Block with a guide (Linux can't see the NVMe disk) |
| Dynamic disk / Storage Spaces / S mode | Block |
| On battery | Require AC |
| Secure Boot | Info only; Lugh boots with it on |
| ESP free space | ≥ 10 MB |
| Disk health | Warn if not Healthy |

## Layout

```
before: [ESP][MSR][C:][Recovery]
after:  [ESP][MSR][C: shrunk][unallocated → Lugh root][LUGH-SETUP ~5 GB][Recovery]
```

LUGH-SETUP sits right after the future root so Lugh can absorb it. The Recovery partition is never moved or resized. LUGH-SETUP holds the ISO's `live/`, the profile's `pool/`, `boot/grub/`, `preset.toml` and `lugh-setup.json`.

## Boot entry

1. Copy shim, GRUB, MokManager and a small `grub.cfg` to `\EFI\lugh-setup\`. The `grub.cfg` finds `LUGH-SETUP` by label and boots `live/` with `boot=live lugh.preset=LABEL=LUGH-SETUP:/preset.toml`.
2. `bcdedit /copy {bootmgr} /d "Lugh Setup"`, set its path to `shimx64.efi`, then `bcdedit /set {fwbootmgr} bootsequence {guid}`: one-time, permanent order unchanged.
3. If the firmware ignores BootNext, the restart screen names this PC's boot-menu key from a vendor table.

## Download & verify

Mirror list from a `stable.json` release index (version, size, SHA-256, signature URL; domain TBD). Resumable to `C:\ProgramData\LughSetup\cache\`. Verify SHA-256 and the detached signature over `SHA256SUMS` with the embedded release key; on mismatch delete and retry once, then stop. Read the ISO via `AttachVirtualDisk`, or a built-in ISO 9660 reader if policy blocks mounting.

## Handoff

The preset gets: locale from the display language, keyboard mapped KLID → XKB, timezone Windows → IANA (CLDR table), sha512-crypt hash computed locally (plaintext wiped), disk serial and the exact free byte range measured **after** the shrink, default OS (Lugh, 5 s menu).

## First-boot cleanup

`lugh-setup-cleanup.service` (oneshot, only if `/etc/lugh/setup-session` exists): check the session id against LUGH-SETUP, delete the partition, grow the Btrfs root into it if adjacent (else leave it and log), remove `\EFI\lugh-setup\` and the firmware entry, delete the marker, leave a success note for Welcome.

## Failure

| When | Result |
|---|---|
| A pre-restart step fails | Auto-undo, explain, offer Retry |
| User clicks Undo | Full restore (BitLocker resumed, hibernation restored) |
| Installer aborts before writing | `result.json` on LUGH-SETUP, reboot into Windows (BootNext was one-time); Setup runs via `RunOnce` and offers Retry/Undo |
| Installer fails after creating partitions | Windows untouched; Undo also deletes Lugh partitions inside the recorded region only |
| Power loss mid-shrink | NTFS resize is transactional; Setup finds the incomplete journal and reconciles |

## Advanced modes

Custom disk/size (slider with min/recommended), local ISO (signature still checked; unsigned needs extra confirmation), Replace Windows (`mode = "erase-disk"`, typed `ERASE`, BitLocker and backup reminders), create bootable USB, download only.

## Signing & distribution

Authenticode-signed (certificate choice pending). SmartScreen will warn until the certificate has reputation; the download page says so. Reproducible CI build ([build-and-release](build-and-release.md)) with published SHA-256. Setup self-updates via `stable.json`.

## UX

Screens: Welcome ("Install Lugh next to Windows. Your files stay where they are.") → Checking your PC (✓/⚠/✕ each with a fix) → Space (draggable Windows | Lugh split with sizes) → You (name, username, password, setup type, start Lugh by default) → BitLocker key (only if needed; checkbox required) → Summary (numbered changes, "Nothing has changed yet") → Preparing (Cancel runs Undo) → Ready to restart.

A blocked check shows only that problem, its cause and the alternative. Measuring shrinkable space can take 10–30 s and says so. Errors offer Copy details (journal + last 200 log lines from `C:\ProgramData\LughSetup\logs\`).

## Security & privacy

Small elevated surface: no plugins, no web view, no remote code, signed images only. The preset sits on a readable FAT partition until first boot, so it holds only a salted hash. The BitLocker key goes only where the user saves it. No telemetry.

## Testing

- VM matrix (QEMU + OVMF + swtpm, Windows 11 eval): BitLocker × Secure Boot × recovery after C: × 100 MB ESP × Fast Startup.
- Fault injection: kill after each journal step; relaunch must reconcile, and Undo must restore the exact layout.
- Installer abort with a mismatched serial returns to Windows with Retry/Undo.
- Five OEM laptops before release, including one with RST VMD (must block). Narrator pass.

## Open questions

- "Remove Lugh" from Windows Setup later?
- OV vs EV certificate, vendor.
- ISO as-is on LUGH-SETUP or a dedicated setup image?
- Keep supporting Windows 10 22H2 (EOL Oct 2025)?
