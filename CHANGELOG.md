# Changelog

## 0.1.0-beta.2 — 2026-12-31

- `status` and `doctor` can query a running daemon without acquiring the capture name.
- Reconnect after bus loss or three failed cycles. Suspend measurement while
  logind reports the session inactive or locked. A systemd watchdog checks progress.
- The per-user installer checks GNOME 51 and skips automatic extension installation on X11.
- The release build tests installation and removal in a temporary home.
- The brightness curve, default sampling interval and GNOME extension are unchanged.

## 0.1.0-beta.1 — 2026-12-28

First public beta: Rust brightness controller, GNOME 51 integration, experimental
X11 and grim backends, systemd user service and prebuilt Linux x86-64 packages.
