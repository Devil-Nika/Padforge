#!/bin/sh
# Instala padlink en modo desarrollo (el binario queda en tu carpeta personal).
# Ejecutar una vez con: sudo sh install-dev.sh
set -eu
user=${SUDO_USER:?ejecutar con sudo}
home=$(getent passwd "$user" | cut -d: -f6)
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
bin="$repo/target/release/ns2pro-bridge"
tray="$repo/src/view/tray/main.py"
[ -x "$bin" ] || { echo "Falta compilar: cargo build --release (esperaba $bin)"; exit 1; }

subst() { sed -e "s|@USER@|$user|g" -e "s|@BIN@|$bin|g" -e "s|@TRAY@|$tray|g" "$1"; }

subst "$here/padlink.service.in" > /etc/systemd/system/padlink.service
subst "$here/49-padlink.rules.in" > /etc/polkit-1/rules.d/49-padlink.rules
install -m 644 "$here/60-padlink-uinput.rules" /etc/udev/rules.d/60-padlink-uinput.rules
udevadm control --reload
udevadm trigger --sysname-match=uinput
chmod 644 /etc/systemd/system/padlink.service /etc/polkit-1/rules.d/49-padlink.rules

runuser -u "$user" -- mkdir -p "$home/.config/autostart" "$home/.local/share/applications"
subst "$here/padlink-tray.desktop.in" | runuser -u "$user" -- tee "$home/.config/autostart/padlink-tray.desktop" >/dev/null
subst "$here/padlink-tray.desktop.in" | runuser -u "$user" -- tee "$home/.local/share/applications/padlink-tray.desktop" >/dev/null

# Mapeo SDL para juegos con SDL viejo
runuser -u "$user" -- mkdir -p "$home/.config/padlink"
runuser -u "$user" -- cp "$here/sdl-mapping.sh" "$home/.config/padlink/sdl-mapping.sh"
grep -q padlink "$home/.profile" 2>/dev/null || printf '\n# padlink: mapeo de botones del Pro Controller 2\n[ -f "$HOME/.config/padlink/sdl-mapping.sh" ] && . "$HOME/.config/padlink/sdl-mapping.sh"\n' >> "$home/.profile"

# Reemplaza al puente anterior (terminal y acceso directo)
pkill -INT -x ns2pro-bridge || true
sleep 1
rm -f "$home/Escritorio/ns2pro-bridge.desktop" "$home/.local/share/applications/ns2pro-bridge.desktop"

systemctl daemon-reload
systemctl enable --now padlink.service
echo "padlink instalado y encendido."
