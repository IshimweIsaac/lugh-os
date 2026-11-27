# Packaging: the Lugh .deb packages

Lugh is installed from its own Debian packages. `make debs` builds them into
`out/debs/`; `make repo` publishes them as the signed local apt repo the ISO
build consumes (`out/repo/`; signing in [signing.md](signing.md)). Sources live
in `packaging/<package>/debian/`; the build script is `scripts/build-debs.sh`.

## Packages

| Package | Arch | Ships |
|---|---|---|
| `lugh-branding` | all | os-release / issue / motd (diverted), GRUB and Plymouth themes, icons, logos, wallpapers |
| `lugh-ui` | all | the `Lugh.UI` QML module and the Lucide icon font, under `/usr/share/lugh/qml/` |
| `lugh-shell` | amd64 | `lugh-shell`, its QML, `lugh-session.target` + `lugh-shell.service` (user units), the `space.lugh.Shell1` D-Bus activation file, `/etc/pam.d/lugh-lock`, launcher aliases |
| `lugh-greeter` | amd64 | `lugh-greeter`, its QML, `/usr/libexec/lugh/greeter-session`, greetd config (diverted) |
| `lugh-session` | all | `lugh-session`, the Wayland session file, the Hyprland config (`/usr/share/lugh/hypr/`), portal config, GTK/foot defaults (`/usr/share/lugh/xdg/`, first in `XDG_CONFIG_DIRS`), gsettings override |
| `lugh-hyprbars` | amd64 | the hyprbars plugin built for the archive's Hyprland (source vendored in `packaging/lugh-hyprbars/src`, update steps in `src/README.Lugh`) |
| `lugh-desktop-minimal` | all | metapackage for the Minimal profile: the packages above, Firefox, foot, pcmanfm-qt, VLC, fonts, PipeWire, NetworkManager |

Dependencies and their reasons are in each `debian/control`. The non-obvious rules:

- **One QML import root.** `/usr/share/lugh/qml` is shared by `lugh-ui`,
  `lugh-shell` and `lugh-greeter`. `Lugh.UI` finds the icon font by a relative
  path from `Lugh/UI/icons/`, so keep that layout. Demos, the gallery and
  generator scripts are not installed.
- **One version.** Every package is `<VERSION>.<patch>` (`0.0` → `0.0.1`).
  `lugh-shell` and `lugh-greeter` depend on exactly their own version of
  `lugh-ui`, because the QML API is not stable yet.
- **Hyprland comes from trixie-backports** (it is not in trixie), with
  `xdg-desktop-portal-hyprland`. A system with these packages needs three apt
  sources besides trixie: the Lugh repo, trixie-backports and Mozilla.
- **`lugh-hyprbars` depends on the exact Hyprland it was built against**:
  Hyprland plugins have no stable ABI. `debian/rules` fails if a needed symbol
  is missing, and the session refuses a plugin whose `.hyprland-version` stamp
  differs from the running Hyprland. **When backports moves Hyprland, rebuild
  this package**, or apt holds Hyprland back and the ISO build fails.
- **Optional services are Recommends.** BlueZ and power-profiles-daemon: their
  control-center tiles hide when the service is missing.

## The greeter and greetd

`lugh-greeter` does not overwrite greetd's conffile: config-package-dev diverts
`/etc/greetd/config.toml` to ours, and removing the package restores Debian's.
Debian's `greetd` package enables `greetd.service`; nothing else needs enabling.

greetd runs `/usr/libexec/lugh/greeter-session` as `_greetd` on VT 7. The
wrapper sets the keyboard, cursor and Qt environment, sources
`/etc/lugh/greeter-session.env` if present (plain `VAR=value` lines), and runs
`cage -s -- lugh-greeter` with output in the journal
(`journalctl -t lugh-greeter`). After three consecutive failures (counted in
`/run/lugh-greeter/failures`, reset by a login or a reboot) it starts
`tuigreet` instead, so a login is always possible.

## Building

```sh
make debs                               # every package -> out/debs/
make debs PKGS="lugh-ui lugh-session"   # only these
make repo                               # publish out/debs to out/repo (signed)
make shell greeter                      # only the two binaries -> out/bin/
```

`scripts/build-debs.sh` runs in the build container
([setup](setup.md)). For each package it assembles
`out/build/<pkg>/`:

1. Copies `debian/` from `packaging/<pkg>/debian/`.
2. Copies every repo path listed in `debian/lugh-sources` (one per line, `#`
   comments) to the same relative path, so `debian/install` reads like the repo
   layout.
3. Restamps the top changelog entry with the version (`LUGH_DEB_PATCH`, default
   1, or `LUGH_DEB_VERSION` for the whole string).
4. Runs `dpkg-buildpackage -us -uc -b`, then lintian (fails on errors only; log
   in `out/build/<pkg>.result/lintian.log`).

### The Rust binaries

`lugh-shell` and `lugh-greeter` are Rust + cxx-qt. Their `debian/rules` call
`scripts/build-env/cargo-deb-build.sh`, which builds from the checkout so
cargo's incremental state stays valid:

- If `out/bin/<name>` exists and none of its inputs (the crate, `crates/`,
  `rust-toolchain.toml`) is newer, it is packaged as is. `make shell` /
  `make greeter` produce it the same way. `LUGH_FORCE_CARGO=1` always compiles;
  release builds must use it from a clean tree.
- Otherwise it installs the pinned toolchain and runs
  `cargo build --release --locked` with targets in `out/shell-target` /
  `out/greeter-target`.

The toolchain and crate registry are cached in the named volumes
`lugh-hello-rustup` and `lugh-hello-cargo` (shared with `make hello`).

### Offline builds

After the first build, rebuilds need no network while the lock files don't
change. `LUGH_CARGO_OFFLINE=1 make debs` passes `--offline` to cargo. A fully
offline build also needs vendored crates (`cargo vendor` into `vendor/`) and
the toolchain baked into the image; neither is done yet.

## Checking the result

In a clean `debian:trixie` container with trixie-backports and Mozilla enabled:

```sh
apt-get install -y ./out/debs/*.deb
dbus-run-session -- lugh-shell --check
QT_QPA_PLATFORM=offscreen lugh-greeter --check
systemd-analyze --user verify /usr/lib/systemd/user/lugh-session.target /usr/lib/systemd/user/lugh-shell.service
desktop-file-validate /usr/share/wayland-sessions/lugh.desktop
Hyprland --verify-config --config /usr/share/lugh/hypr/lugh.lua   # as a non-root user
```
