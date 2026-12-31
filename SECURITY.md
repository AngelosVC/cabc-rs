# Security

Please report security issues privately through [GitHub Security Advisories](https://github.com/AngelosVC/cabc-rs/security/advisories/new).
Include the version, desktop session, affected component and a minimal reproduction.
Do not include credentials, desktop images or unredacted logs. Fixes target the latest beta.

The GNOME extension runs inside Shell. Its sampling endpoint returns mean luma
to the holder of a session bus name. Same-user software can claim that name
when free. Health reports expose version, cycle state and age, never pixel data.
X11 and grim handle images in memory. Use only trusted packages and disable
the extension when removing the daemon.
