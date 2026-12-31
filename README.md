# cabc-rs

[![Rust checks](https://github.com/AngelosVC/cabc-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/AngelosVC/cabc-rs/actions/workflows/ci.yml)
[Download beta.2](https://github.com/AngelosVC/cabc-rs/releases/tag/v0.1.0-beta.2) · [Release notes](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md)

[Español](README.es.md) · Linux x86-64 · GPL-3.0-or-later · Beta

Content-adaptive backlight control for laptops. A dark scene dims the panel;
a bright scene brings it back toward your manual setting. This measures
displayed content, not ambient light. There is no image contrast compensation.

## Desktop support

| Session | Measurement | Validation |
| --- | --- | --- |
| GNOME 51 Wayland | Included Shell extension, primary monitor | GNOME 51.2 virtual desktop: white, black, gray, red, half white |
| X11 | XRandR 1.5 primary or first active monitor, 32-bit BGRX | Rootful nested X server smoke test |
| Sway / Hyprland | `grim` and GNU `timeout`, all outputs | Experimental; PPM parser tested only |
| Plasma Wayland and other compositors | No generic fallback | Unsupported unless explicitly configured with a working `grim` backend |

Requires a Linux backlight device, a session bus, systemd user manager and logind
with `Session.SetBrightness` permission. No root access or udev rules. External
DDC/CI displays are unsupported. On multi-display setups keep the laptop display
primary. Automatic device selection refuses ambiguous devices.

## Install a release (no compiler required)

Download one installer from Releases. Verify the relevant SHA-256 digest
against `SHA256SUMS`. Choose one installation method. A previous user install
overrides system-wide files; remove it before switching to pacman.

**Arch / CachyOS** (current system): `sudo pacman -U ./cabc-rs-bin-0.1.0beta2-1-x86_64.pkg.tar.zst`.
Use `/usr/bin/cabc-rs` for the checks below. Remove with `sudo pacman -R cabc-rs-bin`
after stopping the service and disabling the extension.

**Linux x86-64 with glibc 2.39 or newer and systemd**:

```sh
tar -xzf cabc-rs-0.1.0-beta.2-linux-x86_64.tar.gz
cd cabc-rs-0.1.0-beta.2
./install.sh
```

Both installers include the GNOME extension. The separate extension ZIP is
only for standalone extension updates. Continue with the login and checks below.

## Optional: build from source

Use current stable Rust with Cargo. Review the extension before enabling it:
GNOME extensions execute inside the compositor.

```sh
cargo build --release --locked
sh install.sh --gnome  # omit --gnome outside GNOME
```

## Activate the integration and check it

The per-user installer checks GNOME Shell 51 before installing the extension.
On X11 it skips automatic extension installation. On GNOME 51 Wayland, log out
and back in after installing, then run:

```sh
gnome-extensions enable cabc-rs@cabc-rs.local
```

For any supported session, test from an unlocked desktop:

```sh
~/.local/bin/cabc-rs doctor
~/.local/bin/cabc-rs sample 5
```

Switch between dark and light windows. The second command prints five values
from 0 to 255. Neither command writes brightness. Only `sample` requires the
daemon to be stopped. With the daemon running, `doctor` checks its health
instead of requesting a second sample.

## Diagnostics and upgrades

Run `~/.local/bin/cabc-rs status` for the running version, cycle status and
age. A nonzero exit means there is no recent healthy cycle. `locked-or-inactive`
is expected while locked. `retrying` means a cycle failed. See the journal.
After upgrading with the same installation method, run `systemctl --user
daemon-reload` and `systemctl --user restart cabc-rs.service` if already enabled.
The beta.1 GNOME extension is unchanged.

## Enable

Choose a comfortable brightness on a white background. Stop and disable any
other content-based dimmer first. `run` refuses to start if the user manager
reports an active `cabc-native.service` or `cabc4l.service` at startup. This
check cannot prevent a different controller from starting later. Remove any
legacy indicator-hiding extension; it could suppress unrelated privacy alerts.

```sh
systemctl --user enable --now cabc-rs.service
systemctl --user status cabc-rs.service
journalctl --user -u cabc-rs.service -f
```

On compositors that do not start `graphical-session.target` or import session
variables into systemd, launch `~/.local/bin/cabc-rs run` from desktop autostart
instead. To stop, use `systemctl --user disable --now cabc-rs.service` or stop
the foreground process. The last brightness remains. `sh uninstall.sh` removes
the installed files and keeps your config.

## Behavior and privacy

Optional settings: copy [config.example.toml](config.example.toml) to
`~/.config/cabc-rs/config.toml` and restart the service. Defaults:

- Every 2 s, estimate mean Rec. 601 luma. The first sample adopts the current
  setting. A change greater than 12 luma units triggers a new target:
  `manual × (0.35 + 0.65 × luma / 255)`. Ignore changes smaller than 3% of
  panel range. Fade in four steps over one second.
- Recheck the requested brightness before each write. Any observed external
  change cancels the fade and becomes the next reference, including changes
  from other power managers. Detection is polled. Differences up to 0.01% of
  the panel range are treated as rounding, except changes to or from zero.
- The manual reference and last brightness per device are retained under
  `$XDG_STATE_HOME/cabc-rs` (default `~/.local/state/cabc-rs`). On restart,
  the reference is reused only if brightness still matches. No luma is stored.
- `run` checks logind active and lock hints. If sampling fails, it pauses
  writes and retries. Three consecutive failed cycles rebuild connections and
  the sampling backend. Reconnect delays range from 5 to 60 seconds. A 150 s
  systemd watchdog covers a stalled main loop. Session locks do not count as failures.
- GNOME renders a snapshot up to 192 pixels on its longest side in memory.
  The Shell helper encodes to a memory stream; only the numeric mean goes to
  Rust. No ScreenCast session, portal, indicator manipulation, image files or
  network transfers. The D-Bus client name limits requests but does not
  authenticate software running under the same account. Disable the extension
  to remove the sampling interface.
- X11 reads a full monitor image into RAM. `grim` runs a subprocess and sends
  a reduced PPM through a pipe; compositor capture permissions and indicators
  may apply. No backend writes snapshots to disk.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
dbus-run-session -- cargo test --locked -- --include-ignored
cargo build --locked
bash tests/gnome-smoke.sh
```

The integration test uses a simulated backlight and private D-Bus service.
The optional desktop test needs GNOME 51, Bash, GLib tools and `dbus-run-session`;
it uses an isolated home, session bus and virtual monitor, and tests a separate
X server if Xwayland is available. See [initial measurements](BENCHMARKS.md)
for the capture comparison and physical panel test. Battery use, a full desktop
session, fractional scaling and suspend/resume still need validation.
