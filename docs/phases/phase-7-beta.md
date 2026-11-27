# Phase 7 — Public beta

> Status: **Draft** · Size: **L** · Depends on: Phases 0–6 · Specs: [build-and-release](../specs/build-and-release.md), [system-base](../specs/system-base.md), [bridge](../specs/bridge.md) · Decisions: ADR-003, 022

## Goal

Put Lugh in outside users' hands on real hardware: a public signed apt repo with mirrors, `stable` and `beta` channels, signed ISOs, a website with docs, bug reporting with opt-in crash reports, community Bridge recipes, four launch languages, and completed accessibility and security reviews. The phase ends when the **1.0 exit criteria** below are met.

## Scope

**In:** hardware matrix and certification; public repo, mirrors and channels; signed and reproducibility-checked releases; website and user docs; bug tracker, opt-in crash reporter and feedback app; community recipe pipeline with ratings; **English, Kinyarwanda, French, Swahili**; WCAG 2.2 AA audit; internal and external security review; the beta program.

**Out:** arm64 images (after 1.0); paid support and OEM preinstalls; more languages (community-driven after 1.0).

## Deliverables

| Deliverable | Location | Artifact |
|---|---|---|
| Hardware matrix, certification checklist | `docs/hardware/` | — |
| `lugh report-hw` | `crates/lugh-cli/` | `lugh-cli` |
| Public repo (stable, beta), mirror sync, keyring | `packaging/` | `lugh-archive-keyring` |
| Signed release pipeline | `.github/workflows/` | ISO, `SHA256SUMS`, `SHA256SUMS.sig` |
| Website and docs | separate repo | static site |
| Feedback app and crash reporter | `ui/feedback/`, `crates/lugh-crashd/` | `lugh-feedback` |
| Community recipes | separate repo `lugh-recipes` | signed catalog index |
| Translations | `i18n/` | `lugh-l10n-*` |
| Accessibility and security reports | `docs/audits/` | — |

## Work

1. **Hardware:** tiers Certified (tested every release), Community-verified (`lugh report-hw`), Known issues. Certified covers Intel, AMD and NVIDIA GPUs including hybrid laptops; common Intel, Realtek, MediaTek and Broadcom Wi-Fi; suspend, lid, battery, brightness; HiDPI, 4K, VRR, USB-C docks; touchpads, TrackPoint, controllers; Intel SOF audio and Bluetooth audio; fwupd and Secure Boot on/off. Public, filterable hardware list.
2. **Repo and channels:** production host and domain (open decision, VISION §12); offline primary key with online subkeys; a primary plus two mirrors, one in East Africa if possible; `beta` and `stable` (beta + 2 weeks soak) switchable in Settings; phased rollouts that can be paused; an emergency pull-and-advise process.
3. **Release engineering:** versioning per [build-and-release](../specs/build-and-release.md); signed `SHA256SUMS` with verification steps for Linux, Windows and macOS; two independent builders compare package hashes; automated changelog, known issues and mirror checks.
4. **Website and docs:** download (ISO and Windows Setup), hardware, recipes, docs, community, privacy; user docs for every core feature plus a "Coming from Windows" guide; contributor docs; all in the four languages.
5. **Reporting:** public tracker with templates asking for `report-hw` output; `lugh-crashd` on `systemd-coredump`, **opt-in and off by default**, asked once, with a preview of exactly what is sent; a "Send feedback" form; privacy policy stating no telemetry by default; triage within 3 working days, crashers and data loss within 24 h.
6. **Community recipes:** CI lint, a quarantined VM test install and screenshot proof; two approvals including a maintainer; signed catalog; user ratings (Works / Works with tweaks / Broken) with rate limiting; launch targets are the main game launchers plus 30 popular Windows apps; an honest list of anti-cheat games that won't run.
7. **Translations:** all strings extracted (Qt `.ts` for QML, gettext for daemons and CLI) with a CI lint against hard-coded text; Weblate; 100 % for shell, installer, Windows Setup, Settings, Store and Welcome, ≥ 90 % elsewhere; locale data and font coverage; native-speaker review for Kinyarwanda and Swahili with a glossary.
8. **Accessibility:** WCAG 2.2 AA audit of shell, greeter, installer and all apps; Orca on every core flow; fix blockers and serious issues; publish the report.
9. **Security:** internal review of polkit actions, D-Bus input validation, the Shield escape suite, recipe execution, Windows Setup disk operations and the update signing chain; an external review of Shield, root daemons and signing; `SECURITY.md` with a private disclosure address; Debian security updates through within 24 h.
10. **Beta program:** 100+ testers across the matrix, including Windows switchers and testers in Rwanda; a release every 2–4 weeks with a focus; track install success, crash-free sessions and time-to-fix (opt-in).

## 1.0 exit criteria

1. Install success ≥ 95 % across opt-in reports (Windows Setup and USB).
2. No open data-loss or security-critical bugs; no unresolved shell or compositor crashers in the last two betas.
3. All Certified hardware passes the full checklist.
4. Crash-free sessions ≥ 99 % over the final four weeks (opt-in).
5. VISION §11 performance targets hold on the reference hardware.
6. No open accessibility blockers or serious issues.
7. All high and critical external security findings fixed.
8. Four languages at their coverage targets with native review.
9. Docs cover every core feature in all four languages.
10. License decided (ADR-022) and every component's license file in place.

## Acceptance criteria (this phase's deliverables)

1. A user can verify the ISO signature by following the website steps in each launch language.
2. Switching `beta` ↔ `stable` in Settings shows in `apt policy`.
3. A paused phased rollout stops reaching machines not yet updated.
4. A crashing test component produces a report only with opt-in, and the preview matches the upload.
5. A community recipe goes from submission to signed catalog to installable, with a VM test run attached.
6. Kinyarwanda, French and Swahili can be picked at install (Calamares and Windows Setup) and persist into the desktop.
7. `lugh report-hw` output is reviewable before submission.

## Testing

- Weekly release dry run: build, sign, publish to staging, mirror check, QEMU install from staging.
- Upgrade tests beta N → N+1 and stable → stable, with snapshot rollback.
- i18n lint and pseudo-localised screenshots for overflow; recipe CI.
- Manual per release: Certified matrix, a "Coming from Windows" session with 5+ first-time Linux users, an Orca walkthrough.

## Performance budget

Every earlier budget stays a release gate. Added: Standard ISO ≤ 3.5 GB; typical monthly update ≤ 300 MB; download page ≤ 3 s on 3G; mirror lag ≤ 1 h.

## Risks

| Risk | Mitigation |
|---|---|
| Hardware diversity overwhelms a small team | tiers, Certified list, honest known issues, `report-hw` |
| Too little opt-in crash data | transparent per-crash prompts; an opted-in tester cohort |
| Signing key compromise | offline primary, subkey rotation, HSM where possible, revocation drill |
| Malicious community recipes | two-person review, sandboxed VM test, signed catalog, quarantine by default for new recipes |
| Translation quality for technical terms | glossary, native reviewers, in-context screenshots |
| Slow downloads in East Africa | regional mirror, resumable downloads, torrent option |
| Scope creep from feedback | feature freeze during beta; requests go to a post-1.0 list |

## Exit checklist

Global definition of done ([ROADMAP](../ROADMAP.md)), plus: 1.0 exit criteria reviewed with the founder; hardware list, docs and privacy policy live in four languages; public repo, mirrors, channels and phased updates verified; audit reports published; hosting, license and signing decisions in DECISIONS.md; `docs/releases/phase-7.md` and a 1.0 announcement draft.
