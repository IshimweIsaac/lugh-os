# Installer — Spec

> Status: **Draft** (not started; `installer/` is a placeholder) · Owner phases: **1** (Calamares + profiles), **3** (Lughfile restore), **6** (unattended preset for Windows Setup) · Related ADRs: ADR-008, ADR-009, ADR-010, ADR-011, ADR-013, ADR-014, ADR-018

## Purpose

Calamares (ADR-008) with Lugh branding, QML pages and custom modules, run from the live ISO. Three ways in:

1. **Express:** a handful of screens for most people.
2. **Advanced:** manual partitioning, encryption, filesystem, drivers, Lughfile restore.
3. **Unattended:** driven by a preset file, used by [Windows Setup](windows-setup.md) and CI.

## Requirements

| ID | Requirement |
|---|---|
| FR-1 | Express has at most 6 screens before installing: Welcome, Region & keyboard, Setup type, Disk, Account, Summary. |
| FR-2 | Express disk choices: Erase disk, Install alongside (free space or shrink, with a slider), Replace a partition. Advanced adds manual partitioning. |
| FR-3 | Btrfs by default with the [system-base](system-base.md) subvolume layout; ext4 in Advanced. |
| FR-4 | Optional LUKS2 encryption (Express checkbox, Advanced option). |
| FR-5 | Profile Minimal or Standard, plus combinable extras Gaming and Developer. |
| FR-6 | NVIDIA GPU detected → offer the driver with Secure Boot MOK handling. |
| FR-7 | Lughfile restore from a git URL: system parts during install, user parts at first login. |
| FR-8 | Unattended mode installs from a preset with only a progress screen, and never touches disk space outside the region the preset allows. |
| FR-9 | Minimal and Standard install offline from the ISO pool; Gaming and Developer need network, checked up front. |
| FR-10 | First boot opens Welcome ([settings](settings.md) owns its content). |
| FR-11 | OEM mode: designed for, not shipped before Phase 7. |
| NFR-1 | Minimal on NVMe ≤ 6 min; Standard offline ≤ 9 min. |
| NFR-2 | No destructive action without a plain-language summary of every change; erase needs explicit confirmation. |
| NFR-3 | Keyboard-operable, Orca available (Super+Alt+S), AA contrast, usable at 1280×720. |
| NFR-4 | Lugh pages translatable (Qt `.ts`); first targets rw, en, fr, sw. |

## Packages

| Package | Contents |
|---|---|
| `calamares` (Debian) | framework |
| `lugh-calamares-config` | `/etc/calamares/` settings, module configs, branding, QML pages, custom modules |
| `lugh-calamares-unattended` | `/etc/calamares-unattended/` for `calamares -c` |

## Module sequence

- **show:** welcome (language, Try vs Install, requirements) → locale (GeoIP only if allowed) → keyboard → `lughprofiles` → partition → users → `lughadvanced` (Advanced only: Lughfile URL, kernel, filesystem, IDE) → summary.
- **exec:** partition, mount, unpackfs, machineid, fstab, locale, keyboard, localecfg, luksbootkeyfile, users, displaymanager (greetd + lugh-greeter, ADR-014), networkcfg, hwclock, `lughbtrfs` (subvolumes, snapper, grub-btrfs), packages (remove live-only, add profile packages), `lughdrivers`, `lughlughfile`, services-systemd, initramfscfg, initramfs, bootloader (GRUB via shim, os-prober on), grubcfg, `lughfirstboot`, umount.
- **show:** finished ("Restart now", plus MOK instructions if queued).

Custom modules are Python jobs and QML view modules named `lugh*`; they share state through GlobalStorage keys prefixed `lugh.` (`lugh.profile`, `lugh.extras`, `lugh.lughfileUrl`, `lugh.nvidia`).

## Profiles

| Choice | Meta-package |
|---|---|
| Minimal | `lugh-desktop-minimal` (exists: desktop, Firefox, VLC, foot, file manager) |
| Standard (default) | Minimal + `lugh-profile-standard` (planned) |
| Gaming extra | `lugh-extra-gaming` (planned; enables i386 multiarch, needs network) |
| Developer extra | `lugh-extra-developer` (planned; IDE choice, needs network) |

Profiles are meta-packages, so the same choice can be made later with `lugh profile add <name>`.

## Partitioning

| Choice | Result |
|---|---|
| Erase (UEFI) | GPT: ESP 512 MB FAT32, Btrfs root, no swap partition (zram) |
| Erase + encrypt | ESP, LUKS2 → Btrfs; `/boot` inside the encrypted root with a keyfile in the initramfs, so the passphrase is asked once |
| Alongside | Reuse ESP if ≥ 100 MB (warn if < 256 MB with NVIDIA), Btrfs in free space |
| BIOS (Advanced) | MBR, or GPT with a 1 MB `bios_grub` partition |

Debian's signed GRUB reads LUKS2 only with PBKDF2, not Argon2id. If `/boot` inside LUKS proves fragile, fall back to a separate unencrypted `/boot` and record an ADR.

## Drivers (`lughdrivers`)

1. Detect NVIDIA via PCI vendor `0x10de`; offer the driver if the current series supports the GPU (pre-checked with Gaming).
2. With Secure Boot on: ensure the DKMS MOK exists, `mokutil --import` it with a generated 8-digit one-time password, and show an illustrated walkthrough plus the password on the Finished page.
3. If enrollment is skipped or fails, the system boots on Nouveau/NVK; Settings → Drivers can retry.
4. Other hardware gets packages from a modalias map (e.g. `broadcom-sta-dkms`, firmware).

## Lughfile restore (`lughlughfile`)

1. User enters a git URL (Advanced, or an Express link). Private repos: an HTTPS token held in memory for this clone only, or a generated SSH deploy key to copy.
2. Clone to `/home/<user>/.config/lugh/`, validate with `lugh check`; on errors the user may continue without restoring.
3. Run `lugh apply --system-only` in the target; profile selection shows "From your Lughfile", locked.
4. Enable `lugh-firstboot-apply.service` (user, once) for the user parts, with progress in Welcome. See [lughfile](lughfile.md).

## Unattended preset

Found via kernel parameter `lugh.preset=<device>:<path>` (e.g. `LABEL=LUGH-SETUP:/preset.toml`). `lugh-unattended.service` starts `calamares -c /etc/calamares-unattended` (same exec sequence; show = progress + Finished).

Preset (TOML, `version = 1`) tables: top-level `source` (windows-setup | ci | oem) and `session_id`; `[locale]` language, timezone, keyboard; `[profile]` base, extras, developer_ide; `[account]` full_name, username, `password_hash` (sha512-crypt, never plaintext), autologin, hostname; `[disk]` mode (`free-region`, or `erase-disk` for CI only), disk_serial, region_start_bytes, region_end_bytes, filesystem, encrypt (prompts for a passphrase; secrets never go in presets); `[boot]` default_os, timeout_seconds; `[drivers]` nvidia; `[lughfile]` url; `[after]` cleanup_setup_partition, reboot.

The `lughpreset` module checks before any write:

- Disk matched by serial **and** size, exactly.
- Region unallocated, inside the disk, overlapping no partition.
- On failure: write the reason to `/lugh-setup/result.json` on the setup partition, change no boot entries, reboot. Windows Setup offers Retry or Undo.

## First boot

`lughfirstboot` enables Welcome for the new user (theme, desktop mode, Lughfile sync, featured apps incl. the office suggestion per ADR-013, Bridge intro). Live-only packages (`calamares`, `live-boot`, `live-config`, live session bits) are removed.

## UX

- An **Advanced** toggle on every page adds `lughadvanced` and manual partitioning without losing input.
- Installing: slideshow, real progress with the current step, "Show details" for the log. Done: Restart now (+ MOK steps).
- States: disk scan skeleton; no disk → explain Intel RST/RAID → AHCI; hard blocks only for no disk ≥ 25 GB or < 2 GB RAM, other warnings dismissable; install failure shows the step, Save/Copy log, and the honest disk state ("Your Windows partition was not changed"); offline greys out network-only extras with a Wi-Fi button.
- Keys: Enter Next, Esc Back (confirms if it discards input), Alt+A Advanced, visible focus ring.

## Security & privacy

Passwords live in memory only; presets hold only a hash. Lughfile tokens never touch disk; deploy keys are written 0600 in the user's `~/.ssh`. GeoIP is opt-in and Lugh-hosted. Logs are scrubbed of passwords and tokens.

## Testing

- CI: unattended installs per profile combination, plus encrypted with a test-only passphrase hook.
- Safety: wrong serial, overlapping region, region past disk end must abort with partition tables unchanged (`sfdisk -d` before/after).
- Manual per release: erase/alongside/replace × UEFI/BIOS × encrypt × Btrfs/ext4; dual boot with Windows 11 (BitLocker on/off); NVIDIA MOK on a real Secure Boot laptop; keyboard-only and Orca passes.

## Open questions

- `/boot` inside LUKS vs separate (decide in Phase 1 testing).
- Default IDE for the Developer extra.
- Lughfile link in Express, or Advanced only?
- OEM mode timing.
