# Signing the Lugh apt repository

> Related: ADR-003, [build-and-release](../specs/build-and-release.md) §Signing

Every Lugh apt repo is signed: apt refuses unsigned metadata, and the signature
is how an install knows an update comes from us.

## Keys

| Key | Capability | Lives | Signs |
|---|---|---|---|
| Primary `Lugh Archive Signing Key` | Certify only | Offline: encrypted USB stick + paper backup, held by the founder | Subkeys only |
| dev/beta subkey | Sign | CI secret `LUGH_REPO_GPG_KEY` (subkey only; primary is a stub) | `lugh1-dev`, `lugh1-beta`, nightly ISOs. Rotated yearly |
| stable subkey (later) | Sign | Hardware token, manual release step | `lugh1` stable, release ISOs, `SHA256SUMS` |
| Dev key `Lugh DEV KEY - NOT FOR RELEASE` | Certify + sign | `out/dev-key/`, generated automatically | Local builds only |

All keys are **Ed25519**; trixie's apt verifies with `sqv`, which accepts it
(tested in Phase 0). apt trusts the primary key, so a new subkey needs no change
on users' machines as long as it ships before the old one stops signing.

The public key is published as `lugh.asc` at the repo root (`out/repo/lugh.asc`
locally). The ISO installs it to `/etc/apt/keyrings/lugh.asc` and the Lugh
source references it with `Signed-By:`, never through `trusted.gpg.d/`. Until
Phase 7 picks the real URL and suites, the repo uses suite `trixie`, component
`main`.

## How the build signs

`scripts/repo-publish.sh` (`make repo`) signs inside the build container:

1. If `LUGH_REPO_GPG_KEY` is set, it imports that armored secret subkey into a
   throwaway `GNUPGHOME` in the container's `/tmp` and signs with it
   (`LUGH_REPO_GPG_PASSPHRASE` if the key has one).
2. Otherwise it generates the dev key once into `out/dev-key/` and prints a
   loud warning on every run.
3. aptly writes `Release.gpg` and `InRelease`, exports `out/repo/lugh.asc`, and
   the script checks that `InRelease` verifies against it.

CI (`iso.yml`) passes `secrets.LUGH_REPO_GPG_KEY`; builds without the secret
(fork PRs) fall back to a dev key.

**Never publish anything signed with the dev key.** Its secret sits unencrypted
in `out/dev-key/`. Delete that directory (or `make clean`) for a fresh one;
ISOs built before trust the old key.

Verify by hand:

```sh
gpg --no-default-keyring --keyring ./lugh.kbx --import out/repo/lugh.asc
gpg --no-default-keyring --keyring ./lugh.kbx --verify out/repo/dists/trixie/InRelease
```

## Creating the keys (once, offline)

On an air-gapped machine, with the encrypted stick at `/media/lugh-key`:

```sh
export GNUPGHOME=/media/lugh-key/gnupg; mkdir -m 700 -p "$GNUPGHOME"
gpg --quick-generate-key "Lugh Archive Signing Key <archive@lugh.example>" ed25519 cert 5y
FPR=$(gpg --with-colons --list-secret-keys archive@lugh.example | awk -F: '$1=="fpr"{print $10; exit}')
gpg --quick-add-key "$FPR" ed25519 sign 1y                        # dev/beta subkey
gpg --output lugh-primary-revoke.asc --gen-revoke "$FPR"          # print, store with the paper backup
gpg --export-secret-keys "$FPR" | paperkey --output lugh-primary-paperkey.txt
gpg --armor --export --export-options export-minimal "$FPR" > lugh.asc
```

Publish the fingerprint `$FPR` in the release notes and on the website.

### Exporting the subkey for CI

CI holds only the signing subkey. Export it from a copy of the keyring (so the
offline keyring keeps its passphrase):

```sh
SUB=<signing subkey fingerprint>          # gpg --list-keys --with-subkey-fingerprints "$FPR"
TMP=$(mktemp -d) && cp -a "$GNUPGHOME"/. "$TMP"/
GNUPGHOME=$TMP gpg --passwd "$FPR"        # optional: empty passphrase on the copy
GNUPGHOME=$TMP gpg --armor --export-secret-subkeys "${SUB}!" > lugh-signing-subkey.asc
rm -rf "$TMP"
```

Importing it into an empty keyring must show the primary as a stub (`sec#`).
Store the file as the GitHub secret `LUGH_REPO_GPG_KEY` (plus
`LUGH_REPO_GPG_PASSPHRASE` if it kept one), then `shred -u` it.

## Rotating the signing subkey (yearly)

Start a month before expiry:

1. Offline: `gpg --quick-add-key "$FPR" ed25519 sign 1y`.
2. Export and ship the public key (now with both subkeys): repo root, the
   reference copy, and a `lugh-archive-keyring` update (planned package).
3. After a release cycle, export the new secret subkey and replace
   `LUGH_REPO_GPG_KEY`.
4. Let the old subkey expire, or revoke it (`gpg --edit-key "$FPR"` → `key N` →
   `revkey`) and ship the public key again.

To extend instead: `gpg --quick-set-expire "$FPR" 1y <subkey fpr>` and ship the
refreshed public key; CI needs no change.

## Revocation

**Subkey leaked or CI compromised:** delete the CI secret and pause publishing;
offline, revoke the subkey and add a new one; ship the updated public key;
re-sign every suite; publish an advisory with the exposure window.

**Primary lost or compromised:** publish the revocation certificate, create a
new primary and subkeys, and tell users to replace
`/etc/apt/keyrings/lugh.asc` (with a final update signed by the old key if it
was only lost). This is why the primary never leaves offline media.
