#!/usr/bin/env python3
"""padlink tray: icon and panel with the state of every connected controller.

Layout (this folder is the *view* of padlink; the service is the model and controller):
  status.py   reads the status file written by the service
  service.py  starts and stops the service
  theme.py    colours and CSS        icons.py  tray icons
  panel.py    the panel window       tray.py   tray icon, menu, notifications
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import gi

gi.require_version("Gtk", "3.0")
gi.require_version("Notify", "0.7")
from gi.repository import Gtk, Notify

from panel import Panel
from status import read_status
from tray import Tray, install_css


def preview(png):
    """Dibuja el panel con el estado actual en un PNG (para documentación y pruebas)."""
    install_css()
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
    if len(sys.argv) == 3 and sys.argv[1] == "--preview":
        preview(sys.argv[2])
        return
    Notify.init("padlink")
    Tray()
    Gtk.main()


if __name__ == "__main__":
    main()
