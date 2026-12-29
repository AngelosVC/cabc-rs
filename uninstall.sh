#!/bin/sh
set -eu
[ "$(id -u)" != 0 ] || exit 1
unit="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/cabc-rs.service"
uuid=cabc-rs@cabc-rs.local
dir="${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/$uuid"
if [ -f "$unit" ]; then
    systemctl --user disable --now cabc-rs.service
    rm -f "$unit"
    systemctl --user daemon-reload
fi
if [ -f "$dir/metadata.json" ]; then
    gnome-extensions disable "$uuid" || echo 'Log out to unload the extension.' >&2
    rm -f "$dir/extension.js" "$dir/metadata.json"
    rmdir "$dir" || true
fi
rm -f "$HOME/.local/bin/cabc-rs"
echo 'User configuration retained.'
