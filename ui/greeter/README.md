# lugh-greeter

The Lugh sign-in screen, run by greetd inside the `cage` kiosk compositor. It uses the lock screen's liquid design ([lugh-mode](../../docs/design/lugh-mode.md)): blurred wallpaper, the clock as hero, the password in a glass capsule, small capsules in the bottom corners.

- `qml/`: `main.qml` (window; real backend or `MockGreetd`), `Greeter.qml` (the UI), `MockGreetd.qml` (the backend contract, mocked), the user row, corner capsules, `backend/` adapter, and `GreeterDemo.qml` for screenshots.
- `src/`: the cxx-qt binary that hosts the QML.
- `crates/lugh-greetd`: the Qt-free core: greetd IPC, users (from `/etc/passwd`, avatars from AccountsService or `~/.face`), Wayland sessions, last user/session, logind power.

The QML imports only `Lugh.UI` (`ui/components`), which holds `AuthCapsule`, `Avatar`, `ClockHero` and `LabelButton` shared with the lock screen. It never imports `Lugh.Shell`, whose services belong to the user session.

## Running it

```sh
make greeter                                         # build → out/bin/lugh-greeter
qml6 -I ui/components ui/greeter/qml/main.qml        # QML only, mock backend, password "lugh"
lugh-greeter --demo                                  # real binary, fake users, password "lugh"
lugh-greeter --check                                 # load offscreen, exit 1 on QML problems
QT_QPA_PLATFORM=offscreen scripts/qml-shot.sh ui/greeter/qml/GreeterDemo.qml \
    /tmp/greeter.png 1440 900 900 -- --error --caps
```

Demo flags: `--dark`, `--error`, `--busy`, `--caps`, `--many` (14 users → username field), `--hide`, `--sessions`, `--prompt` (second prompt, answer `123456`), `--info`, `--slow`, `--typed`, `--reduce`, `--a11y`, `--confirm`. `--motion <error-shake|unlock|user-switch> --frames <dir>` saves a frame every 33 ms.

## Behaviour

| State | What shows |
|---|---|
| Idle | clock and date, user row (selected avatar centered), focused password capsule, host name bottom left, layout / accessibility / power bottom right (session picker only with more than one session) |
| Username mode | more than 10 users, none, or `hideUsers`: a username capsule above the password |
| Waiting | spinner in the submit button, field read-only, no user switching |
| Further prompt | e.g. a one-time code: the prompt text becomes the placeholder; masked only if secret |
| Error | the capsule shakes (not under reduce motion), clears and refocuses; the message shows under it. For a typed username, never reveal whether the account exists |
| Signed in | the capsule contracts to a dot, the scene fades, the session starts |

Nothing animates at rest; the clock repaints once a minute. Keyboard: Left/Right (or Home/End) switch users, Enter submits, Esc clears or cancels; Tab goes users → username → password → show password → sign in → session → layout → accessibility → restart → shut down.

## Production wiring

The `lugh-greeter` package installs `/etc/greetd/config.toml` (Debian's is kept as `config.toml.lugh-orig`). greetd runs `/usr/libexec/lugh/greeter-session` as `_greetd` on VT 7; that wrapper sets the environment, runs `cage -s -- lugh-greeter`, and falls back to `tuigreet` after 3 failures. Installed, the greeter loads its QML from `/usr/share/lugh/greeter/qml` and branding from the `lugh-branding` paths. See [packaging](../../docs/dev/packaging.md).

## Backend contract

The binary sets the context property `greetdBackend`; without it, `main.qml` uses `MockGreetd`. `MockGreetd.qml` is the commented reference for these names.

| Properties | |
|---|---|
| `users` `[{userName, realName, avatar}]`, `hideUsers`, `lastUser` | the user row |
| `sessions` `[{id, name, comment, exec}]`, `lastSession` | the session picker |
| `authenticating`, `sessionUser` | conversation state |
| `hostName`, `wallpaper`, `canReboot`, `canPowerOff` | corners and power |
| `layouts`, `layout`, `capsLock` | keyboard |
| `screenReader`, `onScreenKeyboard`, `largeText`, `highContrast` (writable) | accessibility menu |

| Calls | greetd request |
|---|---|
| `createSession(userName)` | `create_session` (cancels an open one first) |
| `respond(text)` | `post_auth_message_response` |
| `cancelSession()` | `cancel_session` |
| `startSession(exec)` | `start_session` |
| `nextLayout()`, `reboot()`, `powerOff()` | — / logind |

| Signals | When |
|---|---|
| `promptRequested(bool secret, string text)` | `auth_message` of type secret or visible |
| `infoMessage(string text)` | `auth_message` of type info or error |
| `authSucceeded()` | success after the last response |
| `authFailed(string message)` | `auth_error`; the session is already cancelled, so the next try calls `createSession` again |
| `sessionStarted()` | `start_session` succeeded |
| `errorOccurred(string message)` | IPC failure or refused power action |

## Known gaps

- The large-text and high-contrast toggles only set flags; `Lugh.UI` has no font scale or high-contrast palette yet.
- Qt blanks `Accessible.name` on password fields, so the field's label is also in `Accessible.description`.
- No fingerprint (fprintd) prompt yet.
