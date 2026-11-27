# iso/: live-build config for the Lugh live ISO

Build with `make iso`, never with the host's live-build: `scripts/build-iso.sh`
runs `lb build` in the Debian trixie build container on a copy of this
directory. Only `iso/cache/` (downloaded .debs, gitignored) is shared with the
host. Setup and troubleshooting: [docs/dev/setup.md](../docs/dev/setup.md).

| Path | What |
|---|---|
| `auto/config` | the `lb config` call (trixie, all components, grub-efi + syslinux, Secure Boot, live user `lugh`, serial console); comments explain the non-obvious options |
| `config/package-lists/` | one `*.list.chroot` per area; `lugh.list.chroot` pulls `lugh-branding` and `lugh-desktop-minimal` |
| `config/archives/` | backports (only the Hyprland stack is pinned there), `lean.pref.chroot` (build-time block list against unwanted Recommends), Mozilla (list, key, pin) and the local Lugh repo (`http://127.0.0.1:8099`, served from `out/repo/` during the build) |
| `config/hooks/normal/` | branding (Plymouth + initramfs), boot marker, desktop (greetd as the only display manager, graphical target), first-boot cleanup |
| `config/includes.chroot/` | files copied into the image: apt keyrings and sources, greetd live config, units, test agent |
| `config/bootloaders/` | GRUB (UEFI) and ISOLINUX (BIOS) menus in Lugh colours |

`scripts/build-iso.sh` stages these before each build (gitignored, don't edit):
`config/archives/lugh.key.chroot` and
`config/includes.chroot/etc/apt/keyrings/lugh.asc` from `out/repo/lugh.asc`,
and `config/bootloaders/grub-pc/live-theme/` from `branding/grub/`.

The Mozilla key is <https://packages.mozilla.org/apt/repo-signing-key.gpg>,
fingerprint `35BA A0B3 3E9E B396 F59C A838 C0BA 5CE6 DC63 15A3`.

## The live desktop

- **Autologin:** `etc/greetd/lugh-live.toml` adds an `initial_session`
  (`lugh-session` as `lugh`). Logging out shows `lugh-greeter`. Password:
  **`live`** (live-config's default).
- **Software rendering:** `etc/lugh/greeter-session.env` lets cage use it; the
  session switches to low power when Hyprland renders with llvmpipe.
- **Dock pins:** `etc/skel/.config/lugh/desktop.toml`.
- **hyprsunset:** its user unit is masked; the shell starts it for Night Light.
- **Test mode:** the test agent and markers run only when QEMU offers the
  virtio-serial port `space.lugh.test`. See
  [testing-desktop](../docs/dev/testing-desktop.md).
