# Changelog

## 0.1.0

Primera versión, basada en ns2pro-bridge 0.4.1.

- Salida como mando estándar del sistema (uinput), que funciona en cualquier juego.
- Hasta 4 controles simultáneos con luces de jugador.
- Batería en porcentaje y aviso de batería baja.
- Registro del motivo de cada desconexión Bluetooth.
- Servicio de systemd sin root, ícono de bandeja y panel de estado.
- Código reorganizado en un único paquete con estructura MVC dentro de `src/`
  (`model`, `view`, `controller`); ver `docs/ARCHITECTURE.md`.
