# Arquitectura

padlink sigue una estructura **MVC**. Todo el código está dentro de `src/`, una carpeta por capa.
Las dependencias van en un solo sentido: `controller` → `view` → `model`. El modelo no conoce a
las otras dos (se comprueba con `grep -rE 'crate::(controller|view)' src/model`, que no debe devolver nada).

```
src/
├── main.rs / lib.rs          punto de entrada y raíz de la biblioteca
├── model/                    lo que ES: datos, reglas y los dispositivos detrás
│   ├── protocol/             protocolo del control (puro, sin entrada/salida)
│   │   └── address, att, gatt, hci, mgmt, pairing, command, input, calibration, advertisement
│   ├── player.rs             asientos de jugador y su estado de conexión
│   ├── battery.rs            porcentaje de batería a partir del voltaje
│   ├── disconnect.rs         significado de los códigos de desconexión Bluetooth
│   ├── status.rs             instantánea de solo lectura para la vista
│   ├── known.rs, cache.rs    controles ya emparejados (se guardan en disco)
│   ├── channels.rs, stats.rs entrada/salida compartida entre piezas y estadísticas
│   ├── bluetooth/            acceso al adaptador (Linux: sockets del kernel; Windows: WinRT)
│   ├── output/               adónde va la entrada
│   │   ├── gamepad.rs        mando virtual (uinput): se presenta como Switch Pro Controller
│   │   └── usb/              dispositivo USB virtual (modo `--output usb`)
│   ├── virtual_usb/          el dispositivo USB emulado: descriptores, informes y USB/IP
│   └── runtime.rs            prioridad del proceso y resolución del temporizador
├── view/                     lo que SE VE
│   ├── status_file.rs        escribe el estado como JSON (`/run/padlink/status.json`)
│   └── tray/                 ícono y panel (Python + GTK), lee ese archivo
└── controller/               lo que DECIDE
    ├── options.rs            opciones de línea de comandos
    ├── app.rs                arranque y apagado
    ├── manager.rs            supervisor de jugadores (modo `--output gamepad`)
    ├── session.rs            reconexión de un solo control (modo `--output usb`)
    ├── connection.rs         diálogo con un control: inicializar, emparejar, correr
    └── elevation.rs          pedir permisos de administrador cuando hacen falta
```

Los tests de varias capas juntas están en `src/tests/`; los de una sola pieza, junto a su código.
Fuera de `src/` solo quedan cosas que no son código fuente: el empaquetado (`packaging/`,
servicio de systemd, reglas de permisos, instaladores), la documentación y la configuración de CI.

## Flujo de datos

1. `controller::manager` busca anuncios Bluetooth con `model::bluetooth` y asigna un asiento
   (`model::player`) a cada control.
2. `controller::connection` inicializa el control, y `model::protocol` traduce sus informes.
3. La entrada llega por `model::channels` a `model::output::gamepad`, que la publica como un mando.
4. Cada segundo, `model::status` toma una instantánea y `view::status_file` la escribe.
   El panel de `view/tray` la lee y la muestra.
