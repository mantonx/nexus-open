# Contributing to Nexus Open

Thanks for taking an interest. Nexus Open is available for Linux today,
and versions for macOS and Windows are planned. Help is especially
welcome with the strip on different distributions and desktops, the
groundwork for macOS and Windows, bug fixes, and new sources and widgets.

## Getting started

1. **Fork** the repository and clone your fork.
2. **Read** [DEVELOPMENT.md](DEVELOPMENT.md): the crates, the tests and the
   development loop.
3. **Open an issue** before starting significant work. It avoids
   duplicate effort and lets us agree on the direction first.

```
git clone https://github.com/<you>/nexus-open.git
cd nexus-open
make hooks                                        # pre-push: fmt, clippy, tests
cargo test -j 6 --workspace --locked
cargo run -j 6 -p nexusd -- run --no-device --demo   # no strip needed
```

A real strip is not required: the renderer, the gestures and the
protocol are tested without hardware. If you have one,
[DEVICE_SETUP.md](DEVICE_SETUP.md) covers access to it.

## Making changes

- **Branch** with a descriptive name (`feat/news-widget`,
  `fix/touch-calibration`).
- **Keep PRs focused**: one feature or fix per PR.
- **Tests**: add tests for new behaviour. A change to what the strip draws
  updates the golden frames on purpose (`make frames`), and the PR says
  why they changed.
- **Comments** explain why, not what: constraints, workarounds and
  measurements that are not obvious from the code.
- **Layout settings** are documented in [docs/LAYOUT.md](docs/LAYOUT.md);
  tests check that its examples parse.

## Writing a source

Anything that prints readings can feed the strip, in any language, with
nothing linked in: see [docs/EXTERNAL_SOURCES.md](docs/EXTERNAL_SOURCES.md)
and the scripts in `examples/sources/`. Built-in sources live in
`crates/nexus-sources`.

## Submitting a pull request

1. `cargo fmt --all --check`, `cargo clippy --workspace --all-targets
   --locked -- -D warnings` and `cargo test --workspace --locked` pass (the
   pre-push hook runs all three).
2. Describe **what** changed and **why**.
3. Reference any related issue with `Fixes #123` or `Relates to #123`.
4. Notes from testing on a real strip are welcome but not required.

## Code style

- `rustfmt` formatting, and no clippy warnings.
- No `unsafe` (the workspace forbids it).
- `nexus-core` stays pure: no USB, sockets or threads, so all of it is
  tested without hardware.
- No code copied from GPL projects. Protocol facts learned from them are
  written up in our own words with the source named: the clean-room rules
  are in [docs/DEVICES_PLAN.md](docs/DEVICES_PLAN.md), the notes in
  `docs/devices/research/`.

## Questions

[Open an issue](https://github.com/mantonx/nexus-open/issues) for
questions too, including design questions and anything you are not sure
about. There is no wrong place to start.
