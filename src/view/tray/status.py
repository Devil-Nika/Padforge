"""Reads the status file the service writes every second (`model::status`)."""
import json
import os
import time

STATUS = os.environ.get("PADLINK_STATUS", "/run/padlink/status.json")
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
