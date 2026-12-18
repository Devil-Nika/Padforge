"""Talks to the Padforge service: reads its status file and turns it on and off."""
import json
import os
import subprocess
import time

UNIT = "padforge.service"
STATUS = os.environ.get("PADFORGE_STATUS", "/run/padforge/status.json")
STALE_AFTER = 6


STATUS = os.environ.get("PADFORGE_STATUS", "/run/padforge/status.json")
STALE_AFTER = 6


def read_status():
    try:
        with open(STATUS) as f:
            status = json.load(f)
    except (OSError, ValueError):
        return None
    # El servicio reescribe el archivo cada segundo; si está viejo, no está corriendo.
    if time.time() - status.get("updated_unix", 0) > STALE_AFTER:
        return None
    return status


def run(verb):
    """Runs `systemctl <verb> padforge.service`; returns an error text, or None on success."""
    result = subprocess.run(["systemctl", "--no-ask-password", verb, UNIT],
                            capture_output=True, text=True)
    return (result.stderr.strip() or "Error") if result.returncode else None


def show_log():
    """Opens the service log in a terminal window."""
    subprocess.Popen(["x-terminal-emulator", "-e", f"journalctl -u {UNIT} -b -f -o cat"])
