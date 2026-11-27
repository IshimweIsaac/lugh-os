# System Base — Spec

> Status: **Draft** (partly implemented: base, branding, Minimal package set) · Owner phases: **0** (base, Btrfs layout, branding), **1** (profiles), **3** (update center) · Related ADRs: ADR-001, ADR-003, ADR-004, ADR-009, ADR-011, ADR-013, ADR-014, ADR-020, ADR-021, ADR-023, ADR-026

## Purpose

What is on disk when Lugh is installed: Debian base, package sets per profile, services, filesystem and snapshots, kernel and drivers, apt sources, updates and security defaults. Plain Debian underneath, nothing that can't be inspected.

Live ISO package lists: `iso/config/package-lists/`. Profile meta-packages: `packaging/`.

## Requirements

| ID | Requirement |
|---|---|
| FR-1 | Debian 13 trixie amd64, `main contrib non-free non-free-firmware` (ADR-001). |
| FR-2 | Profiles Minimal or Standard, plus combinable extras Gaming and Developer ([installer](installer.md) §Profiles). |
| FR-3 | Common Wi-Fi, Bluetooth, GPU, audio firmware and CPU microcode by default. |
| FR-4 | Btrfs layout below, snapper pre/post on every apt transaction, bootable snapshots (ADR-009). |
| FR-5 | zram swap, no disk swap. |
| FR-6 | Firefox from Mozilla's apt repo, pinned over `firefox-esr` (ADR-011). |
| FR-7 | No office suite (ADR-013). |
| FR-8 | Security updates install automatically after a snapshot; others go through the Update Center. |
| FR-9 | Inbound denied by default (firewalld, ADR-023), AppArmor enforcing, no SSH server. |
| FR-10 | Secure Boot works with Debian's signed shim/GRUB/kernel; DKMS modules signed with an enrolled MOK. |
| FR-11 | `/etc/os-release` says Lugh with `ID_LIKE=debian`. |
| FR-12 | No telemetry; no `popularity-contest`. |
| NFR-1 | Idle RAM after 60 s in a 4 GB VM: Minimal ≤ 450 MB, Standard ≤ 750 MB. |
| NFR-2 | Boot to greeter ≤ 12 s on NVMe; no unit adds > 1 s to the critical chain without a recorded reason. |
| NFR-3 | Installed size: Minimal ≤ 6 GB, Standard ≤ 9 GB (excluding snapshots). |
| NFR-4 | Floor: x86-64-v2, 4 GB RAM (8 recommended), 40 GB disk, UEFI recommended. |
| NFR-5 | Orca and an on-screen keyboard installed in every profile, off by default, reachable from the greeter. |

## Package sets

**Core / Minimal** (`lugh-desktop-minimal` + ISO lists):

| Area | Packages |
|---|---|
| Boot | `linux-image-amd64`, `grub-efi-amd64-signed`, `shim-signed`, `plymouth`, `grub-btrfs` (in trixie? else Lugh repo) |
| Firmware | `firmware-linux`, `-misc-nonfree`, `-iwlwifi`, `-realtek`, `-atheros`, `-brcm80211`, `-amd-graphics`, `-sof-signed`, `intel-microcode`, `amd64-microcode` |
| Session | `greetd`, `lugh-greeter`, `lugh-session`, `lugh-shell`, `lugh-branding`, `lugh-hyprbars`, Hyprland from trixie-backports (interim, ADR-012, ADR-026), `xwayland` |
| Plumbing (ADR-020) | PipeWire + WirePlumber, NetworkManager, BlueZ, upower, power-profiles-daemon, polkit, gnome-keyring, xdg-desktop-portal (+ gtk, hyprland), fwupd, flatpak, packagekit |
| Filesystem | `btrfs-progs`, `snapper`, `dosfstools`, `ntfs-3g`, `exfatprogs`, `cryptsetup`, `udisks2` |
| Memory / security | `zram-tools`, `systemd-oomd`, `apparmor`, `firewalld`, `unattended-upgrades` |
| Fonts (ADR-021) | `fonts-inter`, `fonts-jetbrains-mono`, `fonts-noto-core`, `fonts-noto-color-emoji` |
| Apps (ADR-024) | `firefox`, `vlc`, `foot`, `pcmanfm-qt` (shown as Files) |

Lugh Settings, Tasks and the `lugh` CLI are desktop parts and ship in Minimal too; only the Store and Bridge UIs are left out (`lugh profile add standard` adds them).

**Standard** adds light Qt apps (ADR-024): `qimgv`, `qpdfview`, `lxqt-archiver` (+ `7zip`, `unrar-free`), `featherpad`, `qalculate-qt`; printing (`cups`, `ipp-usb`, `avahi-daemon`, `printer-driver-gutenprint`); GStreamer codecs and thumbnailers; `lugh-store`, `lugh-bridge`, `lugh-welcome`.

**Gaming** adds `steam-installer` (enables i386), i386 Mesa, `gamemode`, `mangohud`, controller udev rules, Bridge gaming runtime.

**Developer** adds `git`, `build-essential`, `podman`, `distrobox`, `openssh-server` (disabled), selectable toolchains, and the IDE chosen at install.

## Services

Enabled: greetd, NetworkManager, bluetooth (only with an adapter), upower, power-profiles-daemon, firewalld, apparmor, timesyncd, systemd-oomd, zramswap, snapper-cleanup.timer, grub-btrfsd, fwupd-refresh.timer, apt-daily timers (security only). Standard: cups and avahi, socket-activated. User: pipewire, wireplumber, pipewire-pulse, `lugh-session.target`.

Off or absent: ssh, ModemManager (only if a WWAN modem is found), cups-browsed until a printer is added, NetworkManager-wait-online. Lugh daemons are D-Bus-activated, never always-on.

## Btrfs layout (ADR-009)

| Subvolume | Mount | Snapshotted |
|---|---|---|
| `@` | `/` (includes `/boot`, so kernels roll back too) | yes, snapper `root` |
| `@home` | `/home` | opt-in |
| `@snapshots` | `/.snapshots` | — |
| `@var_log` | `/var/log` | no (logs survive rollback) |
| `@cache` | `/var/cache` | no |
| `@var_tmp` | `/var/tmp` | no |
| `@bridge` | `~/.local/share/lugh/bridge` (nested, created on first use) | no |

Mount options `noatime,compress=zstd:1`. ESP at `/boot/efi`, ≥ 300 MB new, an existing ≥ 100 MB one reused. snapper `root`: no timeline, number cleanup (limit 12, important 6), space limit 0.3, free limit 0.2. Details: [dev/btrfs-layout](../dev/btrfs-layout.md).

**Rollback.** grub-btrfs lists snapshots under "Lugh snapshots" (read-only boot). `lugh rollback <n>` makes a writable copy of snapshot *n*, renames `@` to `@broken-<date>`, renames the copy to `@`, regenerates GRUB and asks to reboot. `snapper rollback` is not used because Debian mounts `/` by `subvol=@`. `/home` is never rolled back.

## Memory & power

zram: zstd, 50 %, priority 100. No hibernation (needs swap = RAM, and lockdown blocks it under Secure Boot); suspend is the sleep mode. systemd-oomd kills a runaway app under memory pressure instead of freezing the desktop. power-profiles-daemon (Balanced; Power Saver on battery < 20 %); no TLP.

## Kernel, graphics, Secure Boot

- Kernel: Debian signed `linux-image-amd64`; the backports kernel (also signed) is an option at install or in Settings. **Lugh never builds its own kernel** (it would need our own Secure Boot key); revisit only by ADR.
- Mesa: backports, or a Lugh repo build if backports lags (userspace, no Secure Boot impact).
- NVIDIA: Nouveau/NVK by default; `nvidia-driver` via DKMS on request.
- Boot chain shim (Microsoft) → GRUB (Debian) → kernel (Debian). DKMS modules use the Debian DKMS MOK, enrolled with a one-time password at install ([installer](installer.md) §Drivers). Lockdown mode is expected under Secure Boot.

## apt sources (deb822)

| File | Source |
|---|---|
| `debian.sources` | trixie, -updates, -security, -backports |
| `lugh.sources` | Lugh repo, suite `lugh1` (or `-beta` / `-dev` by channel), `Signed-By` the Lugh key |
| `mozilla.sources` | packages.mozilla.org |

Pins: Firefox from Mozilla 1000; Lugh repo 600 (only `lugh-*` and deliberate overrides); backports 100, opt-in per package (Hyprland is pinned in). Recommends are off system-wide. See `iso/config/archives/`.

## Updates (`lugh-updated`, `space.lugh.Update1`)

| Kind | Policy |
|---|---|
| Security (Debian-Security + Lugh security) | Automatic via unattended-upgrades between snapper pre/post; reboot is notified, never forced |
| Other apt | Checked daily, downloaded in the background (not on metered), applied by the user or at "Update and shut down" |
| Flatpak | Automatic daily |
| Firmware | fwupd checks weekly; user installs |
| Lugh components | Ordinary apt packages following the channel ([build-and-release](build-and-release.md)) |

The D-Bus interface is in [store](store.md) §D-Bus (`Check`, `Apply`, `ListSnapshots`, `Rollback`; polkit `space.lugh.update.apply` / `.rollback`).

## Security defaults

- firewalld zone `lugh-public`: inbound denied except DHCPv6 client and mDNS (ADR-023).
- AppArmor enforcing; Shield adds its own layers ([shield](shield.md)).
- First user in `sudo`, root locked, yescrypt hashes.
- No listening services on a fresh install except avahi (Standard), checked in CI with `ss -tulpn`.
- Optional LUKS2 at install. Kernel defaults kept; unprivileged user namespaces stay on (Shield, Flatpak, Steam need them).
- Signed apt sources only. Coredumps stay local. Snapshots can retain deleted secrets; Settings → Privacy explains this and offers "Delete all snapshots".

## os-release

`NAME="Lugh"`, `ID=lugh`, `ID_LIKE=debian`, `VERSION_ID`, `VERSION_CODENAME`, `LOGO=lugh-logo`, `DEBIAN_VERSION=13`; `HOME_URL` waits for a domain. Shipped by `lugh-branding`. `/etc/debian_version` is untouched.

## Boot UX

GRUB is Lugh-themed and hidden unless Shift/Esc is held or the last boot failed; then "Start from last good snapshot" is first. Entries: Lugh, Lugh snapshots ›, Windows Boot Manager when dual-booting. Plymouth shows the logo with a thin progress line and the LUKS prompt in the same style.

## Testing

- Boot test ([build-and-release](build-and-release.md)) in UEFI, UEFI + Secure Boot and BIOS: greeter reached, no failed units, only allowed ports, correct os-release.
- Snapshot test: install a package, `lugh rollback`, reboot; package gone, `/var/log` kept.
- Per-profile install: footprint and idle RAM against NFR-1 and NFR-3.
- Phase 7 hardware matrix: Intel/AMD/NVIDIA (NVK and proprietary), Wi-Fi chipsets, SOF audio.

## Open questions

- Is `grub-btrfs` in trixie, or carried in the Lugh repo?
- Keep `pcmanfm-qt` or build Lugh Files in QML (better Shield/Bridge integration)?
- A Lugh-styled terminal later, instead of `foot`?
- `@home` snapshots on by default for Standard?
