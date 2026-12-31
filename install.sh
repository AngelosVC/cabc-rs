#!/bin/sh
set -eu
cd "$(dirname "$0")"
[ "$(id -u)" != 0 ] || { echo 'Install as your desktop user.' >&2; exit 1; }
case "${1:-}" in
    "") if [ "${XDG_SESSION_TYPE:-}" != x11 ]; then
            case ":${XDG_CURRENT_DESKTOP:-}:" in *:GNOME:*) set -- --gnome ;; esac
        fi ;;
    --gnome) ;;
    *) echo 'Usage: sh install.sh [--gnome]' >&2; exit 2 ;;
esac
if [ "${1:-}" = --gnome ]; then
    version=$(LC_ALL=C gnome-shell --version 2>/dev/null || true)
    case "$version" in
        "GNOME Shell 51"|"GNOME Shell 51."*) ;;
        *) echo "This extension requires GNOME Shell 51; detected: ${version:-unknown}. No files installed." >&2
           exit 1 ;;
    esac
fi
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
