#!/usr/bin/env python3
"""Padforge tray: icon and panel with the state of every connected controller.

This folder is Padforge's *view*:
  service.py  reads the status file the service writes, and starts/stops it
  style.py    black-and-red theme and tray icons
  panel.py    the panel window
  main.py     tray icon, menu, low-battery notifications and entry point
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
gi.require_version("XApp", "1.0")
gi.require_version("Notify", "0.7")
from gi.repository import Gdk, GLib, Gtk, Notify, XApp

import service
from panel import Panel
from service import read_status
from style import CSS, LOW_BATTERY, RED, STATE_TEXT, icon_path


def install_css():
    """Loads the black-and-red theme for every window of the application."""
    provider = Gtk.CssProvider()
    provider.load_from_data(CSS.encode())
    Gtk.StyleContext.add_provider_for_screen(
        Gdk.Screen.get_default(), provider, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)


class Tray:
    def __init__(self):
        install_css()
        self.panel = Panel(self)
        self.icon = XApp.StatusIcon()
        self.icon.set_name("Padforge")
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
            path, tip = icon_path("off", "#555"), "Padforge: apagado"
        elif connected:
            path = icon_path(f"on{len(connected)}", RED, str(len(connected)))
            tip = "Padforge: " + ", ".join(
                f"J{p['player']} {p['battery_percent']}%" if p.get("battery_percent") is not None
                else f"J{p['player']}" for p in connected)
        else:
            path, tip = icon_path("wait", "#7a1410"), "Padforge: esperando controles"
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
                        "Padforge", f"Jugador {p['player']}: batería baja ({pct}%)",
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

    def toggle_service(self):
        error = service.run("start" if self.status is None else "stop")
        if error:
            Notify.Notification.new("Padforge", error, "dialog-error").show()
        self.last_key = None

    def show_log(self):
        service.show_log()


def preview(png):
    """Dibuja el panel con el estado actual en un PNG (para documentación y pruebas)."""
    install_css()
    panel = Panel(None)
    panel.update(read_status())
    child = panel.get_child()
    panel.remove(child)
    off = Gtk.OffscreenWindow()
    off.get_style_context().add_class("padforge")
    off.add(child)
    off.show_all()
    while Gtk.events_pending():
        Gtk.main_iteration()
    off.get_pixbuf().savev(png, "png", [], [])


def main():
    if len(sys.argv) == 3 and sys.argv[1] == "--preview":
        preview(sys.argv[2])
        return
    Notify.init("Padforge")
    Tray()
    Gtk.main()


if __name__ == "__main__":
    main()
