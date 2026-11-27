# Developer setup

Everything that builds Lugh runs inside a **Debian 13 "trixie" container**, because Ubuntu-based hosts (KDE neon, the reference host) patch `live-build` and `debootstrap`. The host only runs `make`, a container engine and QEMU. The image (`localhost/lugh-build-env:trixie`) is built from `scripts/build-env/` on first use and rebuilt when it changes. Rust (`make check`) and the shell preview run on the host.

## 1. Host packages

| Host | Install |
|---|---|
| KDE neon, Ubuntu 24.04+, Debian 13 | `sudo apt install make git podman qemu-system-x86 qemu-utils ovmf` |
| Fedora | `sudo dnf install podman make git qemu-system-x86 edk2-ovmf` |
| Arch | `sudo pacman -S podman make git qemu-desktop edk2-ovmf` |

For `make check`, install Rust with [rustup](https://rustup.rs); the toolchain is pinned in `rust-toolchain.toml`. `make preview` also needs Qt 6 on the host (see [ui/shell](../../ui/shell/README.md)).

`scripts/qemu-run.sh` finds OVMF in the usual distro paths. Override with `OVMF_CODE`, `OVMF_VARS_TEMPLATE`, `OVMF_CODE_SB` and `OVMF_VARS_MS_TEMPLATE` (Debian names: `OVMF_CODE_4M.fd`, `OVMF_VARS_4M.fd`, `OVMF_CODE_4M.secboot.fd`, `OVMF_VARS_4M.ms.fd`). Arch ships no VARS file with Microsoft keys, so `make run-uefi-sb` needs one from elsewhere. The VARS templates are copied to `out/OVMF_VARS*.fd` and persist; delete them to reset the firmware.

## 2. Podman or docker

The scripts use podman if installed, else docker; force one with `CONTAINER_ENGINE=docker`. The ISO step runs `lb build` in a `--privileged` container because debootstrap needs real root. If rootless podman fails there with `mknod`/`mount` errors, use `sudo make iso` or docker (you need the `docker` group). Files the container writes are chowned back to you. CI uses docker. Nested containers (toolbox, distrobox) generally can't do privileged builds.

## 3. Make targets

`make help` lists them all. Outputs go to `out/` (git-ignored).

| Target | What it does |
|---|---|
| `debs` | Builds every `packaging/<pkg>/` package in the container → `out/debs/`, with lintian. `PKGS="…"` for some. See [packaging](packaging.md) |
| `repo` | Publishes `out/debs/` as a signed apt repo → `out/repo/`. Uses `LUGH_REPO_GPG_KEY`, else a throwaway dev key. See [signing](signing.md) |
| `iso` | `debs` + `repo`, then `lb build` → `out/lugh-<VERSION>-amd64.iso`, `.sha256`, and the `out/lugh.iso` symlink |
| `shell`, `greeter` | Build `lugh-shell` / `lugh-greeter` in the trixie Qt container → `out/bin/` |
| `preview`, `shots`, `qml-check` | Run the shell in a window, render every state to PNGs, load every QML surface headless. See [ui/shell](../../ui/shell/README.md) |
| `check` | `cargo fmt --check`, `clippy -D warnings`, `cargo test` (the CI `rust` job) |
| `hello` | Builds the cxx-qt smoke test `ui/hello/` (the CI `hello` job) |
| `brand-assets` | Re-renders logo PNGs from the SVGs |
| `build-env` | Builds or refreshes the build container |
| `run-uefi`, `run-uefi-sb`, `run-bios` | Boot the ISO in QEMU (UEFI, UEFI + Secure Boot, SeaBIOS). `Ctrl-a x` quits the serial console |
| `test-boot` (`-uefi`, `-uefi-sb`, `-bios`) | Headless boot in each mode, waiting for `LUGH-BOOT-OK` on serial → `out/boot-times.json`. See [tests/boot](../../tests/boot/README.md) |
| `test-desktop` | Boots to the desktop and drives it → `out/vm-shots/`. See [testing-desktop](testing-desktop.md) |
| `clean` | Removes `out/` (including the dev signing key) and live-build output; keeps `iso/cache/` |

Variables for run and test targets: `ISO=` (default `out/lugh.iso`), `QEMU_MEM`/`QEMU_SMP` (default `4G`/`4`), `QEMU_ACCEL=tcg`, `QEMU_GL=on|off|auto`, `QEMU_EXTRA=`, `BOOT_TIMEOUT=`.

A first build takes 10–30 minutes, mostly downloads; later builds reuse `iso/cache/`.

## 4. CI

- `ci.yml`: `rust` (fmt, clippy, test), `hello` (builds `ui/hello`, then `qmllint` on `ui/**/*.qml`), `shellcheck` (`scripts/**/*.sh`, `iso/auto/*`).
- `iso.yml`: `make debs repo iso` with the `LUGH_REPO_GPG_KEY` secret, uploads the ISO, runs `make test-boot` with KVM, and reports ISO size (budget ≤ 1.2 GB), build time and boot times in the job summary. Serial logs are uploaded on failure.

## 5. Troubleshooting

- **`/dev/kvm` permission denied / "falling back to TCG":** `sudo usermod -aG kvm "$USER"` and log in again. If `/dev/kvm` is missing, enable VT-x/AMD-V in firmware. TCG works, 5–10× slower.
- **`lb build` fails with `mknod`, `mount` or "Operation not permitted":** the container isn't really privileged; see §2.
- **Disk space:** a build needs about 10 GB (chroot, squashfs, ISO, `iso/cache/`, image). `make clean` frees all but the cache; `podman system prune` frees old images. `make hello` adds about 3 GB of images and cargo volumes.
- **Odd errors after changing `iso/config/`:** `make clean`, then build again.
- **`run-uefi-sb` says "Access Denied":** boot a fresh ISO and delete `out/OVMF_VARS.ms.fd` to re-copy it. Lugh uses only Debian's signed shim, GRUB and kernel.
- **Boot test times out but the VM looks fine:** read `out/serial-<mode>.log`; the marker needs `console=ttyS0` and `lugh-boot-marker.service`.
- **Root-owned files in the checkout:** `sudo chown -R "$USER": out iso`, and use the make targets.
