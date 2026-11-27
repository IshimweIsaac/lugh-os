# Testing the desktop in a VM

`make test-desktop` (`scripts/test-desktop.sh`) boots the live ISO in QEMU with UEFI, follows autologin to the desktop, drives it with the keyboard, logs out to the greeter and back in. It screenshots every step and exits non-zero when a step fails. About 2 minutes with KVM.

```sh
make iso
make test-desktop
make test-desktop ARGS="--gl off"     # software rendering
```

The live user is `lugh`, password `live` (`LIVE_PASSWORD` overrides it).

## What it checks

The step list lives in `scripts/test-desktop.sh`; each step has a numbered screenshot in `out/vm-shots/`. In order, it checks:

- **Session start:** the `session-ready` marker, `lugh-shell.service` active, `space.lugh.Shell1` on the bus, the panel and wallpaper layers mapped, the panel's reserved strip.
- **Shell surfaces:** launcher (Super+Space, typing, Esc), quick panel (Super+C), notification center (Super+N), a `notify-send` toast, overview (Super+Tab), workspace switching (Super+Ctrl+arrows), panel focus (Super+B).
- **Lock:** Super+L locks, the password unlocks.
- **Apps:** foot (Ctrl+Alt+T) and Firefox start in an `app-lugh-*.scope`; title bars appear only where expected; maximize, snap and oversized-window clamping respect the panel; Files (Super+E); volume keys change the sink and show the OSD.
- **Robustness:** no QML warnings in the shell journal; `SIGKILL` on `lugh-shell` brings the shell back and leaves apps running; a 10 s idle sample of shell CPU and RSS (reported, not asserted).
- **Greeter:** logout shows the greeter (`greeter-ready`, running as `_greetd`); the password logs back in.

Logs go to `out/vm-logs/`: serial console, shell, greeter and Hyprland logs, the full journal, `numbers.txt` (boot and login times, shell RSS and CPU) and `system.txt` (failed units, package versions).

## How the test reaches the guest

`scripts/qemu-run.sh` sets up three channels:

1. **Serial console.** In a test VM, `lugh-test-markers.service` copies journal lines containing `LUGH-MARK` to serial. The shell and greeter write `LUGH-MARK: session-ready` / `greeter-ready` on their first frame.
2. **QMP:** `screendump` for screenshots, `send-key` for the keyboard, so keys take the real path (Hyprland bind → `space.lugh.Shell1`).
3. **Test agent:** a virtio-serial port named `space.lugh.test`. A udev rule starts `lugh-test-agent.service` only when that port exists, so real hardware never runs it. It runs one base64-encoded shell command per line as root; `as-user '<cmd>'` runs as the desktop user inside their session.

`scripts/lib/vm.py` is the client for QMP and the agent (`key`, `type`, `shot`, `run`, `quit`).

## Graphics

`--gl auto|on|off` (or `QEMU_GL`): `on` uses virgl on a host render node (`QEMU_RENDERNODE` picks one; you need access to it), `off` uses llvmpipe, `auto` picks `on` when it can. On llvmpipe the session switches to low power (no blur, shadows or compositor animation; opaque panels; reduced motion); `LUGH_LOW_POWER=0` disables that detection. Neither mode gives real-hardware numbers.

## Iterating without rebuilding the ISO

```sh
scripts/test-desktop.sh --boot-only      # boot and leave the VM up
vm() { scripts/lib/vm.py --qmp out/vm/qmp.sock --agent out/vm/agent.sock "$@"; }
vm run 'mkdir -p /mnt/out && mount -t 9p -o trans=virtio,ro lughshare /mnt/out'   # out/ from the host
make debs && vm run --timeout 300 'dpkg -i /mnt/out/debs/lugh-*.deb'
vm run "as-user 'systemctl --user restart lugh-shell'"   # or: systemctl restart greetd
scripts/test-desktop.sh --attach         # rerun the steps against this VM
vm quit
```

The live system runs from RAM, so pushed changes are gone at the next boot; rebuild the ISO to confirm. `make run-uefi` opens the same VM in a window.

## Not covered

Real hardware (Wi-Fi, Bluetooth, battery, suspend, GPUs), pointer input, motion (screenshots are stills), and BIOS / Secure Boot boots (`make test-boot` covers those).
