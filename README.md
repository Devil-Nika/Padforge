# Padforge

Usá el **Pro Controller de Nintendo Switch 2 por Bluetooth en Linux**, en cualquier juego,
con o sin Steam. Hasta 4 controles a la vez, con batería en pantalla y un ícono en la
bandeja del sistema.

> **Versión 0.1: experimental.** Probado solo con un control, un adaptador Bluetooth
> (TP-Link UB500, chip Realtek) y Linux Mint 22 (Cinnamon). Puede haber errores.

## Qué hace

- **Funciona en cualquier juego:** el control aparece como un mando normal del sistema
  (se presenta como *Nintendo Switch Pro Controller*), sin depender de Steam.
- **Varios jugadores:** hasta 4. Cada uno tiene su luz de jugador y su mando virtual, que
  se mantiene aunque el control se reconecte.
- **Panel de estado** (negro y rojo): estado de cada control, batería, cantidad de cortes y
  el motivo de cada uno.
- **Liviano:** corre como servicio, usa unos 4 MB de memoria y arranca con la PC.
- **Sin root:** el servicio corre como tu usuario, solo con los permisos de red que exige
  Bluetooth, y se enciende o apaga sin contraseña.

## Instalación

Necesitás [Rust](https://rustup.rs), `python3-gi` con `gir1.2-xapp-1.0` y `gir1.2-notify-0.7`,
y un adaptador Bluetooth con soporte LE.

```sh
git clone https://github.com/Devil-Nika/Padforge.git && cd Padforge
(cd tools && cargo build --release)
sudo sh tools/install.sh
```

Después abrí **Padforge** desde el menú. La primera vez, mantené apretado el botón de
sincronización del control (arriba); las siguientes, apretá **Home**.

Para actualizar, compilá de nuevo y repetí `sudo sh tools/install.sh`.
Para quitarlo: `sudo sh tools/install.sh --uninstall`.

## Estructura

```
src/                      todo el código, con estructura MVC
├── model/                lo que ES: protocolo del control, jugadores, batería, estado,
│                         y el acceso al Bluetooth y al mando virtual
├── view.rs, view/tray/   lo que SE VE: el archivo de estado y el panel (Python + GTK)
├── controller/           lo que DECIDE: arranque, opciones, supervisor de jugadores, sesiones
└── tests/                tests de varias capas (los de una sola pieza van junto a su código)
tools/                    compilación (Cargo, versión de Rust, reglas de calidad) e instalador
```

Las dependencias van en un solo sentido: `controller` → `view` → `model`; el modelo no conoce
a las otras capas.

Cómo fluyen los datos: el supervisor (`controller/manager.rs`) busca controles con
`model/bluetooth`, les asigna un asiento de jugador (`model/player.rs`) y los inicializa
(`controller/connection.rs`). La entrada, traducida por `model/protocol`, llega al mando
virtual (`model/output/gamepad.rs`). Cada segundo se escribe una instantánea
(`model/status.rs`) en `/run/padforge/status.json`, que el panel lee y muestra.

Para desarrollar: `cd tools && cargo test`. El test del mando virtual real se corre aparte
con `cargo test uinput -- --ignored`.

## Limitaciones conocidas

- **GL y GR** no los reconoce Steam para este modelo; fuera de Steam funcionan como botones
  traseros, con el mapeo que instala `tools/install.sh`.
- **Cortes de conexión:** con algunos adaptadores el enlace se corta cada tanto y se
  reconecta solo. El panel muestra el motivo.
- **Vibración y giroscopio:** todavía no llegan al mando virtual.
- **Solo Linux:** probado en Cinnamon; otros escritorios necesitan soporte de ícono de bandeja.
- **La batería es aproximada:** se calcula a partir del voltaje.

## Historial

- **0.1.0:** primera versión, basada en ns2pro-bridge 0.4.1. Mando estándar que funciona en
  cualquier juego, hasta 4 controles con luces de jugador, batería y aviso de batería baja,
  motivo de cada desconexión, servicio sin root, ícono de bandeja y panel. Código en un único
  paquete con estructura MVC.

## Créditos y licencia

Padforge parte de [ns2pro-bridge](https://github.com/Cookiekira/ns2pro-bridge), de Harvey
(Cookiekira) y colaboradores, que resolvió la conexión y el protocolo del control.

- El dispositivo USB virtual (descriptores, informes, manejo de comandos y los datos de prueba
  en `src/model/virtual_usb/fixtures/viiper`) deriva de [VIIPER](https://github.com/Alia5/VIIPER),
  de Alia5 y colaboradores (GPL-3.0; revisión `70e533386271ef3f28a2e0ce0235ab0060d8c336` de
  [Cookiekira/VIIPER](https://github.com/Cookiekira/VIIPER)).
- El protocolo y el emparejamiento se basan en
  [switch2_controller_research](https://github.com/ndeadly/switch2_controller_research).
- El formato del controlador de Windows sigue a [usbip-win2](https://github.com/vadimgrn/usbip-win2)
  (ABI v0.9.6.1–v0.9.8.1).

Licencia: **GPL-3.0-or-later**, igual que los proyectos de los que parte. El texto está en
[LICENSE.txt](LICENSE.txt) y es el mismo que el de VIIPER.

*Padforge no está afiliado a Nintendo. "Nintendo", "Switch" y "Pro Controller" son marcas de
sus dueños.*
