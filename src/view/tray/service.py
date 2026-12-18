"""Turns the systemd service on and off."""
import subprocess

UNIT = "padlink.service"


def run(verb):
    """Runs `systemctl <verb> padlink.service`; returns an error text, or None on success."""
    result = subprocess.run(["systemctl", "--no-ask-password", verb, UNIT],
                            capture_output=True, text=True)
    return (result.stderr.strip() or "Error") if result.returncode else None


def show_log():
    """Opens the service log in a terminal window."""
    subprocess.Popen(["x-terminal-emulator", "-e", f"journalctl -u {UNIT} -b -f -o cat"])
