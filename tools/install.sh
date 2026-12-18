#!/bin/sh
# padlink: instala o desinstala el servicio, el ícono de bandeja y sus permisos.
#
#   cd tools && cargo build --release      # compilar
#   sudo sh tools/install.sh               # instalar o actualizar
#   sudo sh tools/install.sh --uninstall   # desinstalar
set -eu
user=${SUDO_USER:?ejecutar con sudo}
home=$(getent passwd "$user" | cut -d: -f6)
repo=$(cd "$(dirname "$0")/.." && pwd)
lib=/usr/local/lib/padlink
unit=/etc/systemd/system/padlink.service
polkit=/etc/polkit-1/rules.d/49-padlink.rules
udev=/etc/udev/rules.d/60-padlink-uinput.rules
apps="$home/.local/share/applications/padlink-tray.desktop"
autostart="$home/.config/autostart/padlink-tray.desktop"
sdl="$home/.config/padlink/sdl-mapping.sh"
profile_line='[ -f "$HOME/.config/padlink/sdl-mapping.sh" ] && . "$HOME/.config/padlink/sdl-mapping.sh"'

as_user() { runuser -u "$user" -- "$@"; }

if [ "${1:-}" = "--uninstall" ]; then
    systemctl disable --now padlink.service 2>/dev/null || true
    pkill -f "$lib/tray/main.py" || true
    rm -rf "$lib" /var/lib/padlink
    rm -f "$unit" "$polkit" "$udev" "$apps" "$autostart" "$sdl"
    rmdir "$home/.config/padlink" 2>/dev/null || true
    sed -i '/# padlink: mapeo de botones/d; \|\.config/padlink/sdl-mapping\.sh|d' "$home/.profile"
    systemctl daemon-reload
    udevadm control --reload
    echo "padlink desinstalado."
    exit 0
fi

bin="$repo/tools/target/release/ns2pro-bridge"
[ -x "$bin" ] || { echo "Falta compilar: cd tools && cargo build --release"; exit 1; }

# Programa y panel, en una carpeta que solo root puede modificar
install -d -m 755 "$lib/tray"
install -m 755 "$bin" "$lib/ns2pro-bridge"
install -m 644 "$repo"/src/view/tray/*.py "$lib/tray/"
chmod 755 "$lib/tray/main.py"

# Servicio: corre como el usuario, solo con los permisos de red que exige Bluetooth
cat > "$unit" <<UNIT
[Unit]
Description=padlink: controles Bluetooth como mandos estándar
After=bluetooth.service
Wants=bluetooth.service

[Service]
ExecStart=$lib/ns2pro-bridge --output gamepad
Environment=NO_COLOR=1
User=$user
Group=$user
SupplementaryGroups=input
AmbientCapabilities=CAP_NET_ADMIN CAP_NET_RAW CAP_SYS_NICE
CapabilityBoundingSet=CAP_NET_ADMIN CAP_NET_RAW CAP_SYS_NICE
NoNewPrivileges=yes
RuntimeDirectory=padlink
RuntimeDirectoryMode=0755
StateDirectory=padlink
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
KillSignal=SIGINT
Restart=on-failure
RestartSec=3

[Install]
WantedBy=multi-user.target
UNIT

# El usuario puede encender, apagar y reiniciar el servicio sin contraseña
cat > "$polkit" <<RULE
polkit.addRule(function(action, subject) {
    if (action.id == "org.freedesktop.systemd1.manage-units" &&
        action.lookup("unit") == "padlink.service" &&
        ["start", "stop", "restart"].indexOf(action.lookup("verb")) >= 0 &&
        subject.user == "$user" && subject.local && subject.active) {
        return polkit.Result.YES;
    }
});
RULE

# El grupo input puede crear mandos virtuales
echo 'KERNEL=="uinput", SUBSYSTEM=="misc", GROUP="input", MODE="0660"' > "$udev"
chmod 644 "$unit" "$polkit" "$udev"
udevadm control --reload
udevadm trigger --sysname-match=uinput

# Ícono en el menú y al iniciar sesión
as_user mkdir -p "$(dirname "$apps")" "$(dirname "$autostart")" "$(dirname "$sdl")"
for f in "$apps" "$autostart"; do
    as_user tee "$f" >/dev/null <<DESKTOP
[Desktop Entry]
Type=Application
Name=padlink
Comment=Estado de los controles Bluetooth
Exec=$lib/tray/main.py
Icon=input-gaming
Categories=Game;Settings;
DESKTOP
done

# Mapeo de botones para juegos con SDL anterior al Switch 2 (GL/GR como paletas, Captura extra)
as_user tee "$sdl" >/dev/null <<'SDL'
_padlink_map='030000007e0500000920000011810000,Nintendo Switch Pro Controller,a:b0,b:b1,x:b3,y:b2,back:b9,guide:b11,start:b10,leftstick:b12,rightstick:b13,leftshoulder:b5,rightshoulder:b6,dpup:h0.1,dpdown:h0.4,dpleft:h0.8,dpright:h0.2,leftx:a0,lefty:a1,rightx:a2,righty:a3,lefttrigger:b7,righttrigger:b8,misc1:b4,paddle1:b15,paddle2:b14,platform:Linux,'
case "${SDL_GAMECONTROLLERCONFIG:-}" in
  *030000007e0500000920000011810000*) ;;
  "") export SDL_GAMECONTROLLERCONFIG="$_padlink_map" ;;
  *) export SDL_GAMECONTROLLERCONFIG="$SDL_GAMECONTROLLERCONFIG
$_padlink_map" ;;
esac
unset _padlink_map
SDL
grep -qF '.config/padlink/sdl-mapping.sh' "$home/.profile" 2>/dev/null ||
    printf '\n# padlink: mapeo de botones del Pro Controller 2\n%s\n' "$profile_line" | as_user tee -a "$home/.profile" >/dev/null

systemctl daemon-reload
systemctl enable padlink.service
systemctl restart padlink.service
echo "padlink instalado y encendido. Abrí \"padlink\" desde el menú."
