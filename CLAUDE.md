# Nexus Open — Claude Instructions

## Before writing any code

**State the root cause in one sentence. If you can't, investigate first.**

Do not write a fix until you understand why the problem exists. "Try this" is not debugging.

## Before adding any new UI or rendering path

Ask: does the existing system already handle this? The daemon (`nexusd`) draws every 640×48 frame with `nexus-core`, and the settings window's preview is the daemon's own live frame stream over the control socket, the exact bytes going to the strip. Any visual change rendered for the strip already shows in the window. Do not build parallel rendering paths.

## Pace

Do not let user frustration accelerate you into reactive mode. Frustration is a signal to slow down and think, not to produce faster. One correct action after understanding beats three fast wrong ones.

## The workspace

One Cargo workspace (`crates/`); `DEVELOPMENT.md` describes each crate. `nexus-core` is pure (no USB, sockets or threads). The daemon is the only writer of the SQLite store; the window and `nexusctl` send edits over the control socket. Clean-room: never copy GPL code (see `docs/DEVICES_PLAN.md`).

## Build and test

Always cap cargo's jobs: `cargo -j 6` (or `CARGO_BUILD_JOBS=6`). Unlimited parallel builds of this workspace have been OOM-killed.

```
cargo fmt --all --check
cargo clippy -j 6 --workspace --all-targets --locked -- -D warnings
cargo test -j 6 --workspace --locked
```

The pre-push hook (`scripts/hooks/pre-push`) runs the same three.

Golden frames: `crates/nexus-core/tests/frames/`. After a deliberate change to the drawing, look at the new frames, then regenerate them with `NEXUS_UPDATE_FRAMES=1 cargo test -j 6 -p nexus-core --test frames` and say which changed and why.

## Dev loop

- **Deploy the daemon as the user service**: `CARGO_BUILD_JOBS=6 scripts/nexusd-dev-install.sh`. It builds a release, installs to `~/.local/bin`, and restarts `nexusd.service`. It replaces the service the user runs every day.
- **Test the settings window** with the throwaway capture rig, `scripts/ui-rig/rig.sh` (its own daemon with no device, store, runtime folder and session bus, in a headless KWin). Never test on the real strip, the user's running daemon or the user's live layout. Always `rig.sh down` when done.
- **Touch**: `nexusd trace FILE` records raw touches beside the running daemon; `cargo run -p nexus-core --example replay -- FILE` shows what each was read as. Recordings that must keep working live in `crates/nexus-core/tests/traces/` (named by gesture: `tap-*`, `hold-*`, `swipe-*`, `pick-*`, `menu-*`).
- **Without hardware**: `nexusd run --no-device --demo`. Beside the user's daemon it needs its own `XDG_RUNTIME_DIR` and `--db` (the rig does this); never point it at the user's store.
- **Package**: `MAKEPKG_FLAGS=--nodeps packaging/nexusd/arch/build-local.sh` builds the Arch package from `git archive HEAD`, so commit first. `docs/RELEASE_CHECKLIST.md` covers the deb, rpm, tarball and the release.
