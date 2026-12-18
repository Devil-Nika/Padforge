"""Look of the tray: the black-and-red theme and the tray icons (small cached SVGs)."""
import os

from gi.repository import GLib

ICON_DIR = os.path.join(GLib.get_user_cache_dir(), "padforge", "icons")
RED = "#e10600"
LOW_BATTERY = 15

CSS = f"""
window.padforge, offscreen.padforge, .padforge {{ background: #0b0b0b; color: #f2f2f2; }}
.padforge .title {{ color: {RED}; font-weight: 800; font-size: 15pt; letter-spacing: 2px; }}
.padforge .muted {{ color: #8a8a8a; }}
.padforge .card {{ background: #151515; border: 1px solid #2a2a2a; border-left: 4px solid {RED};
                  border-radius: 6px; padding: 10px 12px; }}
.padforge .card.off {{ border-left-color: #444; }}
.padforge .player {{ color: {RED}; font-weight: 800; font-size: 20pt; }}
.padforge .card.off .player {{ color: #555; }}
.padforge .state {{ font-weight: 700; }}
.padforge levelbar trough {{ background: #262626; border: none; min-height: 8px; border-radius: 4px; }}
.padforge levelbar block.filled {{ background: {RED}; border-radius: 4px; }}
.padforge levelbar block.empty {{ background: transparent; }}
.padforge button {{ background: #1c1c1c; color: #f2f2f2; border: 1px solid #3a3a3a;
                   border-radius: 5px; padding: 4px 12px; box-shadow: none; text-shadow: none; }}
.padforge button:hover {{ border-color: {RED}; color: #fff; }}
.padforge button.primary {{ background: {RED}; border-color: {RED}; color: #fff; font-weight: 700; }}
"""

STATE_TEXT = {
    "connected": "Conectado",
    "connecting": "Conectando…",
    "reconnecting": "Reconectando (apretá Home)",
}


ICON_DIR = os.path.join(GLib.get_user_cache_dir(), "padforge", "icons")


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
