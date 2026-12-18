"""Look of the panel: black with red accents."""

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
