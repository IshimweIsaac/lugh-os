# Contributing to Lugh

## Before you start

- Plans and specs are indexed in [docs/README.md](docs/README.md). A change that alters behaviour described in a spec updates that spec in the same PR.
- A new major decision (a dependency, a protocol, a default) gets a new ADR in [DECISIONS.md](docs/DECISIONS.md). Other docs state the decision without citing it; the reasoning lives only there.
- Set up your machine with [docs/dev/setup.md](docs/dev/setup.md). `make help` lists every target.

## Pull requests

1. Branch from `main` as `<type>/<short-topic>`, e.g. `fix/boot-marker-timeout`. One topic per PR.
2. Run the checks below before pushing. If you touched `iso/`, `branding/` or `packaging/`, also run `make iso && make test-boot`; if you touched the desktop, `make test-desktop`.
3. Say what changed and why, link the phase task, spec section or ADR, and add screenshots for any visible change.
4. CI must be green and one maintainer must approve. PRs are squash-merged, so the PR title must be a conventional commit.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/), with a [DCO](https://developercertificate.org/) sign-off (`git commit -s`; `git rebase --signoff main` signs a whole branch). Unsigned commits are not merged.

```
<type>(<scope>): <imperative summary, ≤ 72 chars>

<what and why, wrapped at 72>

Signed-off-by: Your Name <you@example.com>
```

- **Types:** `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore`, `style`, `revert`.
- **Scopes:** the directory or component: `iso`, `branding`, `common`, `shell`, `greeter`, `session`, `packaging`, `ci`, `docs`, …
- Breaking changes: `feat(shell)!: …` plus a `BREAKING CHANGE:` footer.

## Code style

CI enforces these.

| Language | Check |
|---|---|
| Rust | `make check` (`cargo fmt --check`, `clippy -D warnings`, `cargo test`); toolchain pinned in `rust-toolchain.toml` |
| QML | `qmllint` clean, and `make qml-check` loads every surface without warnings |
| Shell | `#!/usr/bin/env bash`, `set -euo pipefail`, `shellcheck` clean |
| Debian packaging | no `lintian` errors (`make debs` runs it) |
| All | [`.editorconfig`](.editorconfig) |

- New source files start with an SPDX header: `SPDX-License-Identifier: GPL-3.0-or-later`.
- D-Bus names use the placeholder `space.lugh.*` until a domain is chosen.
- Changes on a hot path (shell, compositor, boot) state their effect against the budgets in [shell-performance](docs/dev/shell-performance.md) or the phase doc.

## UI

Every UI follows [DESIGN-SYSTEM.md](docs/DESIGN-SYSTEM.md): tokens instead of hard-coded values, shared components from `ui/components/` (LughUI), every interactive state (§7), visible keyboard focus, nothing conveyed by color alone, and reduced motion respected. Check light (the default) and dark.

## Bugs and security

Open an issue with the Lugh version (`cat /etc/os-release`), what you did, expected and got, plus `journalctl -b` when relevant. Report security issues privately to the maintainers.

## License

Contributions are licensed under [GPL-3.0-or-later](LICENSE).
