#!/bin/sh
# Ejecutar con: sudo sh uninstall.sh
set -u
home=$(getent passwd "${SUDO_USER:?ejecutar con sudo}" | cut -d: -f6)
systemctl disable --now padlink.service
pkill -f padlink-tray.py
rm -f /etc/systemd/system/padlink.service /etc/polkit-1/rules.d/49-padlink.rules \
      /etc/udev/rules.d/60-padlink-uinput.rules \
      "$home/.config/autostart/padlink-tray.desktop" "$home/.local/share/applications/padlink-tray.desktop"
rm -rf /var/lib/padlink
systemctl daemon-reload
udevadm control --reload
echo "padlink desinstalado."
