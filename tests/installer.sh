#!/bin/bash
set -euo pipefail
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export HOME="$root" XDG_CONFIG_HOME="$root/config" XDG_DATA_HOME="$root/data"
export PATH="$root/bin:$PATH" XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=ubuntu:GNOME
mkdir "$root/bin"
tar -xzf "$1" -C "$root"
cd "$root"/cabc-rs-*
for cmd in systemctl gnome-extensions; do
    ln -s /usr/bin/true "$root/bin/$cmd"
done
printf '#!/bin/sh\necho "GNOME Shell $VERSION"\n' > "$root/bin/gnome-shell"
chmod +x "$root/bin/gnome-shell"
if VERSION=50.4 ./install.sh; then exit 1; fi
test ! -e "$HOME/.local/bin/cabc-rs"
VERSION=51.2 ./install.sh
ext="$XDG_DATA_HOME/gnome-shell/extensions/cabc-rs@cabc-rs.local/extension.js"
test -f "$ext"
"$HOME/.local/bin/cabc-rs" --help
./uninstall.sh
test ! -e "$ext"
test ! -e "$HOME/.local/bin/cabc-rs"
XDG_SESSION_TYPE=x11 VERSION=50.4 ./install.sh
test ! -e "$ext"
./uninstall.sh
