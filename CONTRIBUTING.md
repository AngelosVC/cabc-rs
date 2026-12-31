# Contributing

For bugs, include your distribution, session type, compositor version,
installation method, expected behavior and reproduction steps. Redact usernames,
paths and unrelated journal entries. See [Security](SECURITY.md) for private reports.

Start from `main`. Use stable Rust and run the [development checks](README.md#development).
Use a private session bus for tests marked ignored. Never test a second writer
against a live panel. Include regression tests for controller changes. For a
new desktop backend, explain which monitor is measured, required permissions,
what happens on lock and which hardware was tested.

By submitting a contribution you agree to its distribution under GPL-3.0-or-later.
