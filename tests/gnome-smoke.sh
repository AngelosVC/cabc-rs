#!/bin/bash
# Run a disposable GNOME 51 desktop on its own bus, home and Wayland socket.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} != --inside ]]; then
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    cat > "$tmp/bus.conf" <<'XML'
<busconfig>
  <type>session</type><listen>unix:tmpdir=/tmp</listen>
  <policy context="default">
    <allow send_destination="*"/><allow receive_sender="*"/><allow own="*"/>
  </policy>
</busconfig>
XML
    env -u DISPLAY -u WAYLAND_DISPLAY -u DBUS_SESSION_BUS_ADDRESS \
        HOME="$tmp" XDG_RUNTIME_DIR="$tmp" XDG_DATA_HOME="$tmp/data" CABC_TEST_HOME="$tmp" \
        XDG_CONFIG_HOME="$tmp/config" XDG_CACHE_HOME="$tmp/cache" \
        XDG_STATE_HOME="$tmp/state" XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME \
        GSETTINGS_BACKEND=keyfile LIBGL_ALWAYS_SOFTWARE=1 \
        timeout 35 dbus-run-session --config-file="$tmp/bus.conf" -- bash tests/gnome-smoke.sh --inside
    exit
fi
[[ "$HOME" == "${CABC_TEST_HOME:?isolated test environment required}" && -f "$HOME/bus.conf" ]]
uuid=cabc-rs@cabc-rs.local
dir="$XDG_DATA_HOME/gnome-shell/extensions/$uuid"
mkdir -p "$dir"
cp integrations/gnome/metadata.json "$dir"
cp integrations/gnome/extension.js "$dir/sample.js"
cat > "$dir/extension.js" <<'JS'
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import LocalLuma from './sample.js';
export default class Fixture extends LocalLuma {
    enable() {
        super.enable();
        Main.overview.hide();
        this.panel = new Clutter.Actor({width: 1280, height: 720});
        global.stage.add_child(this.panel);
        this.half = new Clutter.Actor({width: 640, height: 720, opacity: 0});
        this.half.set_background_color(new Cogl.Color({red: 255, green: 255, blue: 255, alpha: 255}));
        this.panel.add_child(this.half);
    }
    async SampleAsync(args, invocation) {
        const [red, green, blue] = [
            [255,255,255], [0,0,0], [128,128,128], [255,0,0], [0,0,0],
        ][this.index ?? 0];
        this.index = (this.index ?? 0) + 1;
        this.half.opacity = this.index === 5 ? 255 : 0;
        this.panel.set_background_color(new Cogl.Color({
            red, green, blue, alpha: 255}));
        await super.SampleAsync(args, invocation);
    }
    disable() {
        this.panel.destroy();
        super.disable();
    }
}
JS
gsettings set org.gnome.shell enabled-extensions "['$uuid']"
gnome-shell --headless --wayland --no-x11 --virtual-monitor 1280x720 >"$HOME/log" 2>&1 &
pid=$!
trap 'status=$?; kill "$pid" 2>/dev/null || true; if ((status)); then tail -25 "$HOME/log"; fi' EXIT
gdbus wait --session --timeout 12 org.gnome.Shell
for i in {1..30}; do
    if gdbus introspect --session --dest org.gnome.Shell --object-path /org/cabcrs/Luma | grep -q Sample; then break; fi
    sleep 0.2
done
bin=${CABC_BIN:-target/debug/cabc-rs}
"$bin" sample 5 | tee "$HOME/result"
diff -u <(printf '255.00\n0.00\n128.00\n76.25\n127.50\n') "$HOME/result"
if command -v Xwayland >/dev/null; then
    # A separate rootful X server in the test desktop, never the host display.
    coproc XTEST { WAYLAND_DISPLAY=wayland-0 Xwayland -displayfd 1 -geometry 640x480 -nolisten tcp -retro -noreset; }
    read -r -t 5 display <&"${XTEST[0]}"
    DISPLAY=":$display" XDG_SESSION_TYPE=x11 "$bin" sample
fi
