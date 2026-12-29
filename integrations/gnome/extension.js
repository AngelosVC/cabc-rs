import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Mtk from 'gi://Mtk';
import Shell from 'gi://Shell';
import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const xml = `<node><interface name="org.cabcrs.Luma">
    <method name="Sample"><arg direction="out" type="d"/></method>
</interface></node>`;

function average(image) {
    const bytes = image.get_pixels();
    const stride = image.get_rowstride();
    const channels = image.get_n_channels();
    const w = image.get_width();
    const h = image.get_height();
    let total = 0;
    for (let y = 0; y < h; y++) {
        for (let x = 0; x < w; x++) {
            const i = y * stride + x * channels;
            total += bytes[i] * 299 + bytes[i + 1] * 587 + bytes[i + 2] * 114;
        }
    }
    return total / (1000 * w * h);
}

export default class LocalLuma extends Extension {
    enable() {
        this._last = -Infinity;
        this._lockdown = new Gio.Settings({schema_id: 'org.gnome.desktop.lockdown'});
        this._watch = Gio.bus_watch_name(Gio.BusType.SESSION, 'org.cabcrs.Client',
            Gio.BusNameWatcherFlags.NONE, (_bus, _name, owner) => this._owner = owner,
            () => this._owner = null);
        this._object = Gio.DBusExportedObject.wrapJSObject(xml, this);
        this._object.export(Gio.DBus.session, '/org/cabcrs/Luma');
    }

    disable() {
        this._object.unexport();
        this._object = null;
        Gio.bus_unwatch_name(this._watch);
        this._owner = null;
        this._lockdown = null;
    }

    _allowed(sender) {
        return sender === this._owner && Main.sessionMode.currentMode === 'user' &&
            !Main.screenShield?.locked && !this._lockdown.get_boolean('disable-save-to-disk');
    }

    async SampleAsync(_args, invocation) {
        const sender = invocation.get_sender();
        const now = GLib.get_monotonic_time();
        if (!this._allowed(sender) || this._busy || now - this._last < 900000) {
            invocation.return_dbus_error('org.cabcrs.Unavailable', 'Sampling paused or busy');
            return;
        }
        this._busy = true;
        this._last = now;
        try {
            const {x, y, width, height} = Main.layoutManager.primaryMonitor;
            const rect = new Mtk.Rectangle({x, y, width, height});
            const scale = Math.min(1, 192 / Math.max(width, height));
            const content = global.stage.paint_to_content(rect, scale, null,
                Clutter.PaintFlag.NO_CURSORS);
            const stream = Gio.MemoryOutputStream.new_resizable();
            const image = await Shell.Screenshot.composite_to_stream(
                content.get_texture(), 0, 0, -1, -1, 1, null, 0, 0, 1, stream);
            stream.close(null);
            if (!this._allowed(sender))
                throw new Error('Session changed');
            invocation.return_value(new GLib.Variant('(d)', [average(image)]));
        } catch (e) {
            invocation.return_dbus_error('org.cabcrs.Unavailable', String(e));
        } finally {
            this._busy = false;
        }
    }
}
