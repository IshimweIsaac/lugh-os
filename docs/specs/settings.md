# Lugh Settings — Spec

> Status: **Draft** · Owner phase: **2** (mode switching completed in Phase 5) · Related ADRs: ADR-006, ADR-007, ADR-010, ADR-018, ADR-020, ADR-021

## Purpose

One app to configure everything, laid out the way Windows and macOS users expect, backed by a daemon so every setting can be scripted and stored in the Lughfile.

- **UI:** `lugh-settings` (QML + cxx-qt). Not started.
- **Daemon:** `lugh-settingsd`, session bus `space.lugh.Settings1`, the single writer of `~/.config/lugh/desktop.toml`. Not started; until it exists the shell reads the file directly (`lugh_shell_core::config`) and Customize writes shell-only settings to `lugh-shell.conf`.

## Requirements

### Functional
| ID | Requirement |
|---|---|
| FR-1 | The pages in §Pages, each with a stable ID for deep links (`lugh-settings appearance`, `lugh-settings://network/wifi`). |
| FR-2 | **Appearance:** Light (default, ADR-010) / Dark / Auto; six accent presets (DESIGN-SYSTEM §2.3); wallpaper (bundled, folder, slideshow); **desktop mode Lugh / Classic / Focus**; icon theme, cursor, fonts, window-button side, transparency. |
| FR-3 | Changes apply live with no logout, including the mode switch (≤ 300 ms). |
| FR-4 | Search across pages, labels, keywords and Windows terms ("Control Panel", "taskbar", "default programs", "Wi-Fi password"). |
| FR-5 | Every setting readable and writable over D-Bus and `lugh settings get/set/list/reset`. |
| FR-6 | User settings persist in `desktop.toml`, which the [Lughfile](lughfile.md) includes. |
| FR-7 | Pages appear only when their backing component exists (Bluetooth adapter, Bridge installed, battery). |
| FR-8 | "Reset this page" and "Reset all", with confirmation and 10 s undo. |
| FR-9 | System-wide settings (users, time zone, hostname, update policy) need polkit and say "requires administrator". |

### Non-functional
| ID | Requirement |
|---|---|
| NFR-1 | Cold start to first page ≤ 400 ms on reference hardware. |
| NFR-2 | `lugh-settingsd` ≤ 15 MB RSS, D-Bus activated, exits after 60 s idle. |
| NFR-3 | Fully keyboard-operable; every control has an accessible name; WCAG 2.2 AA. |
| NFR-4 | Works from 640 px wide (sidebar collapses into a page stack) to 4K. |
| NFR-5 | Atomic writes (temp + rename); a corrupt file falls back to defaults and keeps a `.bak`. |

## Design

### Architecture
- `lugh-settings` → D-Bus → `lugh-settingsd` → `desktop.toml`; settingsd emits `Changed(key, value)`, and the shell, compositor and `lugh-configd` (Lughfile recording) subscribe.
- Pages wrapping system services (Network, Bluetooth, Sound, Power, Users, Date & Time) talk to NetworkManager, BlueZ, UPower, power-profiles-daemon, WirePlumber, localed, timedated, hostnamed and AccountsService directly. settingsd stores only Lugh's own settings.
- Theme bridge: on theme or accent change, settingsd writes GTK 3/4 `settings.ini`, the dconf `color-scheme` (GTK, libadwaita, Flatpak), `kdeglobals` hints for Qt, and the portal's `org.freedesktop.appearance` keys.

### D-Bus `space.lugh.Settings1` (`/space/lugh/Settings1`)
| Member | Notes |
|---|---|
| `Get(s key) → v` | dotted key, e.g. `appearance.theme` |
| `Set(s key, v value)` | validated; errors `…Error.InvalidValue`, `…Error.UnknownKey` |
| `Reset(s key)` | key may be a prefix |
| `List(s prefix) → a{sv}` | |
| `Describe(s key) → (s type, v default, s summary, as allowed)` | drives the UI and CLI help |
| `SetMode(s mode)` | `lugh` \| `classic` \| `focus` (§Mode switching) |
| signals `Changed(s key, v value)`, `ModeChanged(s mode)`; property `SchemaVersion u` | |

### `desktop.toml` schema
`schema = 1`. The sections the shell already reads (`appearance`, `desktop`, `dock`, `bar`, `notifications`, `accessibility`, `bindings`) are documented with their defaults and ranges in `lugh_shell_core::config`; that is the source of truth for them. Sections owned by later apps:

```toml
[appearance]               # additions: auto_dark = { mode = "sun" }, cursor_theme, cursor_size, font_ui, font_mono, wallpaper_slideshow_minutes
[taskbar]                  # Classic: position, alignment, pinned
[focus]                    # Focus: layout = "dwindle" | "master", gaps_inner, gaps_outer, bar = "thin" | "hidden"
[input]                    # keyboard_layouts, repeat_delay_ms, repeat_rate, touchpad = { tap_to_click, natural_scroll, three_finger_swipe }
[privacy]                  # location, recent_files, shield_auto_quarantine_downloads (shield.md)
```
Compositor sections are in [compositor](compositor.md) §Configuration. Unknown keys survive writes. Migrations are numbered functions in settingsd that bump `schema`.

### Mode switching
`SetMode` persists `desktop.mode`, has the compositor apply the mode's layout policy, decorations and binding preset (Phases 1–4 via the shell's Hyprland adapter, Phase 5 via `lugh-shell-v1`), then emits `ModeChanged`; the shell cross-fades its layout ([shell](shell.md) §Mode switching). Classic and Focus are best effort in Phases 1–4 and complete in Phase 5.

### CLI
`lugh settings list [prefix] | get <key> | set <key> <value> | reset <key> | mode <mode>`; `lugh-settings <page-id>` opens a page.

### polkit actions
`space.lugh.settings.system-time` (time zone, NTP), `.hostname`, `.users` (add/remove, account type), `.login` (greeter options, auto-login); all admin. Network, Bluetooth and power use their services' own actions.

## Pages
Sidebar with search, content pane with cards of grouped rows; 960×680 default, 640×480 minimum.

| Group | Page (ID) | Contents |
|---|---|---|
| Personalize | Appearance (`appearance`) | theme cards with previews, accents, wallpaper, transparency |
| | Desktop & Dock (`desktop`) | three mode cards with animated previews; per-mode options |
| | Fonts (`fonts`) | UI and mono font, scaling, hinting |
| Devices | Displays (`displays`) | arrangement, resolution, refresh, fractional scale, VRR, night light; 15 s "Keep changes?" revert |
| | Input (`input`) | layouts, shortcuts, mouse, touchpad gestures, tablet |
| | Sound (`sound`) | devices, volume, per-app volume |
| | Bluetooth (`bluetooth`) | pair, connect, battery levels |
| | Printers (`printers`) | CUPS |
| Connectivity | Network (`network`) | Wi-Fi, Ethernet, VPN, proxy, hotspot, show Wi-Fi password (polkit every time) |
| System | Power (`power`) | profile, screen off, suspend, lid, battery health |
| | Notifications (`notifications`) | DND schedule, per-app banners and sounds |
| | Default apps (`default-apps`) | browser, mail, files, media, terminal, `.exe` handler (Bridge / ask / off) |
| | Users (`users`) | accounts, avatar, password, auto-login, fingerprint |
| | Date & language (`region`) | language, formats, time zone, input methods |
| | Accessibility (`accessibility`) | reduce motion, high contrast, text size, Orca, sticky keys, zoom |
| | Privacy & Security (`privacy`) | location, recent files, mic/camera indicators, Shield defaults, Secure Boot status, firewall |
| | Updates (`updates`) | summary, Update Center link ([store](store.md)), automatic security updates, snapshot retention |
| | Lughfile (`lughfile`) | repo, status, Sync, Export, Apply, history |
| | About (`about`) | logo, version from `/etc/os-release`, hardware, kernel, mode, "Copy system info" (local only) |

States: skeleton rows while loading; empty states with an action ("No printers — Add printer"); inline errors with Retry; admin-only cards show a lock and "Unlock" (polkit); disabled controls state why. Keyboard: type or Ctrl+F to search, Ctrl+1..9 sidebar groups, Alt+← back in narrow layout.

## Security & privacy
settingsd runs as the user with no privileges; system changes go through system services and polkit. No telemetry.

## Testing
Schema validation, migrations N → N+1 with fixtures, atomic write and corrupt-file recovery; headless `Set` → `Changed` → shell applies; mode switch < 300 ms; Qt Quick Test per page with light/dark/high-contrast screenshots and an accessibility-name check.

## Open questions
- Fingerprint support level at launch.
- Per-monitor modes (Focus on the external display only): out of scope for v1?
