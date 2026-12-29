# Initial measurements — 0.1.0

These results cover the capture path and a separate hardware check. They are
not measurements of battery life or total CPU usage on a user's desktop.

## Capture comparison

GNOME Shell 51.2, headless virtual monitor, 1920×1080 at 144 Hz, Intel i915.
Two runs in opposite order: baseline / Python / Rust, then Rust / Python /
baseline. Each measurement followed two warm-up samples and lasted about
16 seconds. Both implementations read the same sequence of solid gray levels
every two seconds: 80, 180, 115, 220, repeated twice. All 16 readings per
implementation matched. No brightness writes during timing.

| Path | Client CPU (% of one core) | Median client RSS (MiB) | Shell CPU (% of one core) |
| --- | ---: | ---: | ---: |
| No sampler | — | — | 1.06 / 0.50 |
| Python + Mutter ScreenCast + single-frame GStreamer | 3.53 / 3.14 | 31.55 / 31.61 | 1.28 / 1.15 |
| Rust release `sample` + GNOME extension | <0.1 / <0.1 | 7.52 / 7.54 | 0.87 / 1.37 |

Client CPU uses process CPU time including reaped children divided by wall
time. Rust registered no additional clock ticks at this resolution; this does
not imply zero work. RSS excludes child processes and the compositor. The
sampled Python process tree peaked at 68.24 and 54.79 MiB, including its
transient GStreamer process; shared pages may be counted twice. Rust moves
the averaging into GNOME Shell. The Shell differences changed sign between
runs, so no reliable compositor CPU improvement can be inferred.

## Physical panel

With the previous controller frozen, a temporary harness called the Rust
GNOME backend, controller and logind panel modules against `intel_backlight`
(maximum 96000). Synthetic luma 255 → 195 → 255 produced requested brightness
53063 → 44947 → 53063, verified in sysfs after each transition. The original
controller resumed with its manual reference intact. This checks the real
brightness control path, not optical luminance or long-running service behavior.
