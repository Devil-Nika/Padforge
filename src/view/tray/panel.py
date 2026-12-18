"""The status panel window: one card per player seat."""
import time

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, Gtk

from style import STATE_TEXT


class Panel(Gtk.Window):
    def __init__(self, app):
        super().__init__(title="Padforge")
        self.app = app
        self.get_style_context().add_class("padforge")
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
        title = Gtk.Label(label="PADFORGE", xalign=0)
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
