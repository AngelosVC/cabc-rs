#!/bin/sh
set -eu
cd "$(dirname "$0")"
[ "$(id -u)" != 0 ] || { echo 'Install as your desktop user.' >&2; exit 1; }
case "${1:-}" in
    "") case ":${XDG_CURRENT_DESKTOP:-}:" in *:GNOME:*) set -- --gnome ;; esac ;;
    --gnome) ;;
    *) echo 'Usage: sh install.sh [--gnome]' >&2; exit 2 ;;
esac
if [ -f Cargo.toml ]; then
    cargo build --locked --release --target-dir target
    bin=target/release/cabc-rs
else
    bin=./cabc-rs
fi
"$bin" --help >/dev/null
install -Dm755 "$bin" "$HOME/.local/bin/cabc-rs"
install -Dm644 systemd/cabc-rs.service "${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/cabc-rs.service"
if [ "${1:-}" = --gnome ]; then
    dir="${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/cabc-rs@cabc-rs.local"
    install -d "$dir"
    install -m644 integrations/gnome/extension.js integrations/gnome/metadata.json "$dir/"
    echo 'After logging back in: gnome-extensions enable cabc-rs@cabc-rs.local'
fi
systemctl --user daemon-reload
echo 'Installed without activation. Run ~/.local/bin/cabc-rs doctor before enabling.'
