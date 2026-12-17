#!/usr/bin/env python3
"""padlink: icono de bandeja y panel (negro y rojo) con el estado de los controles."""
import json
import os
import subprocess
import time

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("XApp", "1.0")
gi.require_version("Notify", "0.7")
from gi.repository import GLib, Gtk, Gdk, Notify, XApp  # noqa: E402

UNIT = "padlink.service"
STATUS = os.environ.get("PADLINK_STATUS", "/run/padlink/status.json")
ICON_DIR = os.path.join(GLib.get_user_cache_dir(), "padlink", "icons")
RED = "#e10600"
LOW_BATTERY = 15

CSS = f"""
window.padlink, offscreen.padlink, .padlink {{ background: #0b0b0b; color: #f2f2f2; }}
.padlink .title {{ color: {RED}; font-weight: 800; font-size: 15pt; letter-spacing: 2px; }}
.padlink .muted {{ color: #8a8a8a; }}
.padlink .card {{ background: #151515; border: 1px solid #2a2a2a; border-left: 4px solid {RED};
                  border-radius: 6px; padding: 10px 12px; }}
.padlink .card.off {{ border-left-color: #444; }}
.padlink .player {{ color: {RED}; font-weight: 800; font-size: 20pt; }}
.padlink .card.off .player {{ color: #555; }}
.padlink .state {{ font-weight: 700; }}
.padlink levelbar trough {{ background: #262626; border: none; min-height: 8px; border-radius: 4px; }}
.padlink levelbar block.filled {{ background: {RED}; border-radius: 4px; }}
.padlink levelbar block.empty {{ background: transparent; }}
.padlink button {{ background: #1c1c1c; color: #f2f2f2; border: 1px solid #3a3a3a;
                   border-radius: 5px; padding: 4px 12px; box-shadow: none; text-shadow: none; }}
.padlink button:hover {{ border-color: {RED}; color: #fff; }}
.padlink button.primary {{ background: {RED}; border-color: {RED}; color: #fff; font-weight: 700; }}
"""

STATE_TEXT = {
    "connected": "Conectado",
    "connecting": "Conectando…",
    "reconnecting": "Reconectando (apretá Home)",
}


def icon_svg(fill, text):
    """Icono: cuadrado negro con un mando y, opcionalmente, el número de jugadores."""
    badge = ""
    if text:
        badge = (f'<circle cx="49" cy="15" r="13" fill="{RED}" stroke="#0b0b0b" stroke-width="3"/>'
                 f'<text x="49" y="21" font-family="sans-serif" font-weight="900" font-size="18" '
                 f'fill="#fff" text-anchor="middle">{text}</text>')
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
<rect x="2" y="2" width="60" height="60" rx="12" fill="#0b0b0b"/>
<path d="M14 26c-4 0-7 4-8 12-1 7 1 12 5 12 3 0 5-3 8-7h26c3 4 5 7 8 7 4 0 6-5 5-12-1-8-4-12-8-12z"
 fill="{fill}"/>
<rect x="17" y="34" width="10" height="3" fill="#0b0b0b"/><rect x="20.5" y="30.5" width="3" height="10" fill="#0b0b0b"/>
<circle cx="42" cy="33" r="2.4" fill="#0b0b0b"/><circle cx="47" cy="38" r="2.4" fill="#0b0b0b"/>
{badge}</svg>"""


def icon_path(name, fill, text=""):
    os.makedirs(ICON_DIR, exist_ok=True)
    path = os.path.join(ICON_DIR, f"{name}.svg")
    data = icon_svg(fill, text)
    try:
        with open(path) as f:
            if f.read() == data:
                return path
    except OSError:
        pass
    with open(path, "w") as f:
        f.write(data)
    return path


def read_status():
    try:
        with open(STATUS) as f:
            status = json.load(f)
    except (OSError, ValueError):
        return None
    # El servicio reescribe el archivo cada segundo; si está viejo, no está corriendo.
    if time.time() - status.get("updated_unix", 0) > 6:
        return None
    return status


class Panel(Gtk.Window):
    def __init__(self, app):
        super().__init__(title="padlink")
        self.app = app
        self.get_style_context().add_class("padlink")
        self.set_default_size(360, -1)
        self.set_resizable(False)
        self.set_keep_above(True)
        self.set_skip_taskbar_hint(True)
        self.set_type_hint(Gdk.WindowTypeHint.UTILITY)
        self.connect("delete-event", lambda *a: self.hide() or True)
        self.connect("focus-out-event", lambda *a: self.hide())

        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        box.set_border_width(14)
        self.add(box)
        head = Gtk.Box(spacing=8)
        title = Gtk.Label(label="PADLINK", xalign=0)
        title.get_style_context().add_class("title")
        self.summary = Gtk.Label(xalign=1)
        self.summary.get_style_context().add_class("muted")
        head.pack_start(title, False, False, 0)
        head.pack_end(self.summary, False, False, 0)
        box.pack_start(head, False, False, 0)

        self.cards = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        box.pack_start(self.cards, False, False, 0)

        self.hint = Gtk.Label(xalign=0, wrap=True, max_width_chars=44)
        self.hint.get_style_context().add_class("muted")
        box.pack_start(self.hint, False, False, 0)

        buttons = Gtk.Box(spacing=8)
        self.toggle = Gtk.Button()
        self.toggle.connect("clicked", lambda *_: app.toggle_service())
        log = Gtk.Button(label="Registro")
        log.connect("clicked", lambda *_: app.show_log())
        buttons.pack_start(self.toggle, True, True, 0)
        buttons.pack_start(log, False, False, 0)
        box.pack_start(buttons, False, False, 0)

    def card(self, player, info):
        frame = Gtk.Box(spacing=12)
        frame.get_style_context().add_class("card")
        number = Gtk.Label(label=f"P{player}")
        number.get_style_context().add_class("player")
        frame.pack_start(number, False, False, 0)
        col = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=4)
        frame.pack_start(col, True, True, 0)
        if info is None:
            frame.get_style_context().add_class("off")
            empty = Gtk.Label(label="Libre", xalign=0)
            empty.get_style_context().add_class("muted")
            col.pack_start(empty, False, False, 0)
            return frame
        state = info["state"]
        if state != "connected":
            frame.get_style_context().add_class("off")
        label = Gtk.Label(label=STATE_TEXT.get(state, state), xalign=0)
        label.get_style_context().add_class("state")
        col.pack_start(label, False, False, 0)
        pct = info.get("battery_percent")
        if pct is not None:
            row = Gtk.Box(spacing=8)
            bar = Gtk.LevelBar(min_value=0, max_value=100, value=pct)
            bar.set_size_request(150, -1)
            text = f"{pct}%" + (" · cargando" if info.get("charging") else "")
            row.pack_start(bar, True, True, 0)
            row.pack_start(Gtk.Label(label=text), False, False, 0)
            col.pack_start(row, False, False, 0)
        drops = info.get("drops", 0)
        extra = f"Cortes: {drops}"
        if info.get("last_drop_unix"):
            when = time.strftime("%H:%M", time.localtime(info["last_drop_unix"]))
            extra += f" · último {when}"
            if info.get("last_drop_reason"):
                extra += f"\n{info['last_drop_reason']}"
        detail = Gtk.Label(label=extra, xalign=0)
        detail.get_style_context().add_class("muted")
        col.pack_start(detail, False, False, 0)
        return frame

    def update(self, status):
        for child in self.cards.get_children():
            child.destroy()
        players = {p["player"]: p for p in (status or {}).get("players", [])}
        for n in range(1, 5):
            self.cards.pack_start(self.card(n, players.get(n)), False, False, 0)
        connected = sum(1 for p in players.values() if p["state"] == "connected")
        if status is None:
            self.summary.set_text("apagado")
            self.hint.set_text("El servicio está apagado.")
            self.toggle.set_label("Encender")
            self.toggle.get_style_context().add_class("primary")
        else:
            self.summary.set_text(f"{connected} conectado" + ("s" if connected != 1 else ""))
            self.hint.set_text("Control nuevo: mantené el botón de sincronización. "
                               "Control conocido: apretá Home.")
            self.toggle.set_label("Apagar")
            self.toggle.get_style_context().remove_class("primary")
        self.cards.show_all()


class Tray:
    def __init__(self):
        provider = Gtk.CssProvider()
        provider.load_from_data(CSS.encode())
        Gtk.StyleContext.add_provider_for_screen(
            Gdk.Screen.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        self.panel = Panel(self)
        self.icon = XApp.StatusIcon()
        self.icon.set_name("padlink")
        self.icon.connect("activate", self.on_activate)
        self.menu = Gtk.Menu()
        self.lines = []
        self.toggle_item = Gtk.MenuItem()
        self.toggle_item.connect("activate", lambda *_: self.toggle_service())
        log_item = Gtk.MenuItem(label="Ver registro")
        log_item.connect("activate", lambda *_: self.show_log())
        quit_item = Gtk.MenuItem(label="Cerrar ícono")
        quit_item.connect("activate", lambda *_: Gtk.main_quit())
        self.fixed = [Gtk.SeparatorMenuItem(), self.toggle_item, log_item, quit_item]
        self.icon.set_secondary_menu(self.menu)
        self.status = None
        self.last_key = None
        self.warned = set()
        self.refresh()
        GLib.timeout_add_seconds(1, self.refresh)

    def on_activate(self, _icon, button, _time):
        if button != 1:
            return
        if self.panel.get_visible():
            self.panel.hide()
        else:
            self.panel.update(self.status)
            self.panel.show_all()
            self.panel.present()

    def refresh(self):
        status = read_status()
        self.status = status
        players = (status or {}).get("players", [])
        key = json.dumps(status and {k: v for k, v in status.items() if k != "updated_unix"},
                         sort_keys=True)
        if key == self.last_key:
            return True
        self.last_key = key
        connected = [p for p in players if p["state"] == "connected"]
        if status is None:
            path, tip = icon_path("off", "#555"), "padlink: apagado"
        elif connected:
            path = icon_path(f"on{len(connected)}", RED, str(len(connected)))
            tip = "padlink: " + ", ".join(
                f"J{p['player']} {p['battery_percent']}%" if p.get("battery_percent") is not None
                else f"J{p['player']}" for p in connected)
        else:
            path, tip = icon_path("wait", "#7a1410"), "padlink: esperando controles"
        self.icon.set_icon_name(path)
        self.icon.set_tooltip_text(tip)
        self.rebuild_menu(status, players)
        if self.panel.get_visible():
            self.panel.update(status)
        for p in connected:
            pct = p.get("battery_percent")
            tag = (p["address"], "low")
            if pct is not None and pct <= LOW_BATTERY and not p.get("charging"):
                if tag not in self.warned:
                    self.warned.add(tag)
                    Notify.Notification.new(
                        "padlink", f"Jugador {p['player']}: batería baja ({pct}%)",
                        "battery-caution").show()
            elif pct is not None and pct > LOW_BATTERY + 5:
                self.warned.discard(tag)
        return True

    def rebuild_menu(self, status, players):
        for child in self.menu.get_children():
            self.menu.remove(child)
        if status is None:
            lines = ["Servicio apagado"]
        elif not players:
            lines = ["Sin controles: apretá Home o sincronizar"]
        else:
            lines = []
            for p in players:
                text = f"Jugador {p['player']}: {STATE_TEXT.get(p['state'], p['state'])}"
                if p.get("battery_percent") is not None:
                    text += f" · {p['battery_percent']}%"
                lines.append(text)
        for line in lines:
            item = Gtk.MenuItem(label=line)
            item.set_sensitive(False)
            self.menu.append(item)
        self.toggle_item.set_label("Encender" if status is None else "Apagar")
        for item in self.fixed:
            self.menu.append(item)
        self.menu.show_all()

    def systemctl(self, verb):
        result = subprocess.run(["systemctl", "--no-ask-password", verb, UNIT],
                                capture_output=True, text=True)
        if result.returncode:
            Notify.Notification.new("padlink", result.stderr.strip() or "Error",
                                    "dialog-error").show()

    def toggle_service(self):
        self.systemctl("start" if self.status is None else "stop")
        self.last_key = None

    def show_log(self):
        subprocess.Popen(["x-terminal-emulator", "-e", f"journalctl -u {UNIT} -b -f -o cat"])


def preview(png):
    """Dibuja el panel con el estado actual en un PNG (para documentación y pruebas)."""
    provider = Gtk.CssProvider()
    provider.load_from_data(CSS.encode())
    Gtk.StyleContext.add_provider_for_screen(
        Gdk.Screen.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
    panel = Panel(None)
    panel.update(read_status())
    child = panel.get_child()
    panel.remove(child)
    off = Gtk.OffscreenWindow()
    off.get_style_context().add_class("padlink")
    off.add(child)
    off.show_all()
    while Gtk.events_pending():
        Gtk.main_iteration()
    off.get_pixbuf().savev(png, "png", [], [])


def main():
    import sys
    if len(sys.argv) == 3 and sys.argv[1] == "--preview":
        preview(sys.argv[2])
        return
    Notify.init("padlink")
    Tray()
    Gtk.main()


if __name__ == "__main__":
    main()
