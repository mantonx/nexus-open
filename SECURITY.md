# Security Policy

## Supported versions

| Version | Supported |
| ------- | --------- |
| latest  | ✅        |

Security fixes go into the latest release only.

## Scope

Nexus Open runs as you, as a systemd user service (`nexusd`), never as
root. What it exposes:

- **The control socket**, `$XDG_RUNTIME_DIR/nexus-open.sock`. Only your
  own processes can reach it; there is no network listener and no token.
  Anything that can write to it can change your layout, including the
  commands a widget runs.
- **Commands the layout runs.** Tap and hold actions, launchers and
  external sources start programs with your privileges, with no shell
  unless the layout asks for one. Import layouts only from people you
  trust, and read them first: they are plain TOML.
- **The strip's hidraw node.** The packaged udev rule
  (`70-nexus-open.rules`) gives the person at the seat access to the
  strip's hidraw nodes, and no other device.
- **Network**: outgoing requests only, for the weather and news sources
  the layout uses.

The service runs in a systemd sandbox (read-only system, no new
privileges, a system call filter); `packaging/systemd/nexusd.service`
says what that does and does not cover in a user unit.

## Reporting a vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities.

Report it privately on GitHub: **Report a vulnerability** on the
[Security page](https://github.com/mantonx/nexus-open/security). Or email
**matthew.panton@gmail.com**.

Include:
- A description of the vulnerability and its potential impact
- Steps to reproduce
- Any suggested fix (optional but appreciated)

You can expect an acknowledgement within 48 hours and a resolution timeline within 7 days for confirmed vulnerabilities.
