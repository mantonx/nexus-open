---
name: release
description: Publish a new version of Nexus Open (the Rust app). Follows docs/RELEASE_CHECKLIST.md — set the version in the four places, run the checks, tag, push the tag. CI builds and install-tests the packages and publishes the GitHub release.
user-invocable: true
---

# /release — Publish a New Version

`docs/RELEASE_CHECKLIST.md` is the procedure; read it first and follow it.
This skill is the short form. Never create the GitHub release by hand: the
release workflow (`.github/workflows/release.yml`) creates it once every
package has passed its container install test.

## 1. Determine the version

If the user gave one (e.g. `/release 0.4.1`), use it without a leading `v`.
Otherwise suggest one from the commits since the last `v*` tag
(`feat` → minor, only `fix` → patch) and ask the user to confirm.

## 2. Set it in all four places (the workflow fails if any differs)

- `Cargo.toml`: `[workspace.package] version`, then
  `cargo update --workspace --offline` so `Cargo.lock` follows
- `packaging/nexusd/arch/PKGBUILD`: `pkgver`, and `pkgrel=1`
- `packaging/nexusd/rpm/nexus-open.spec`: `Version:` and a `%changelog` entry
- `packaging/desktop/io.nexus.open.metainfo.xml`: a new `<release>` on top

Do not edit `CHANGELOG.md`: the release notes come from git-cliff
(`cliff.toml`) in the workflow.

## 3. Check

```bash
cargo fmt --all --check
cargo clippy -j 6 --workspace --all-targets --locked -- -D warnings
cargo test -j 6 --workspace --locked
MAKEPKG_FLAGS=--nodeps packaging/nexusd/arch/build-local.sh
```

Commit the version bump (`release: vX.Y.Z`) once all pass. The clean-machine
test on the real strip (checklist section 3) is the user's to do; ask
whether it was done before tagging.

## 4. Tag and push — only with the user's go-ahead

```bash
git tag -a vX.Y.Z -m "Nexus Open X.Y.Z"
git push origin <branch> && git push origin vX.Y.Z
```

## 5. After CI

Wait for the workflow to finish, then verify the release itself, not the
exit code: the files and `SHA256SUMS` are attached, and an installed
package's `nexusd --version` prints the tag's version (checklist section 4).
The AUR update is still manual (checklist section 5).
