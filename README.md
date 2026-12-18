# padlink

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
- **Más seguro que sudo:** el servicio corre como tu usuario, solo con los permisos de red que
  Bluetooth exige, y no pide contraseña para encender o apagar.

## Instalación (desde el código fuente)

Necesitás [Rust](https://rustup.rs), `python3-gi` con `gir1.2-xapp-1.0` y `gir1.2-notify-0.7`,
y un adaptador Bluetooth 5 con soporte LE.

```sh
git clone <URL-de-este-repositorio> padlink && cd padlink
cargo build --release
sudo sh packaging/linux/install-dev.sh
```

Después abrí **padlink** desde el menú. La primera vez, mantené apretado el botón de
sincronización del control (arriba); las siguientes, apretá **Home**.

Para quitarlo: `sudo sh packaging/linux/uninstall.sh`.

## Estructura del código

Todo el código está en `src/`, con estructura MVC (`model`, `view`, `controller`). Ver
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Cómo funciona

El Pro Controller de Switch 2 no usa el emparejamiento Bluetooth normal: habla Bluetooth LE
con un protocolo propio. padlink se conecta directamente, traduce los botones y crea un mando
virtual con `uinput`.

La base es [ns2pro-bridge](https://github.com/Cookiekira/ns2pro-bridge), de Harvey (Cookiekira)
y colaboradores, que resolvió el protocolo y la conexión. padlink agrega la salida como mando
estándar, el soporte de varios controles, la lectura de batería, el registro del motivo de cada
corte y el panel. Su documentación original está en [docs/](docs/).

## Limitaciones conocidas

- **GL y GR** no los reconoce Steam para este modelo; fuera de Steam funcionan como botones
  traseros con el mapeo incluido (`packaging/linux/sdl-mapping.sh`).
- **Cortes de conexión:** con algunos adaptadores el enlace se corta cada tanto y se
  reconecta solo. El panel muestra el motivo.
- **Vibración y giroscopio:** el puente original los soporta, pero no se expone aún en el mando
  virtual.
- Solo Linux (probado en Cinnamon; otros escritorios necesitan soporte de ícono de bandeja).
- **El porcentaje de batería es aproximado** y se calcula a partir del voltaje.

## Licencia

GPL-3.0-or-later, igual que el proyecto del que parte. Ver [LICENSE.txt](LICENSE.txt) y
[THIRD_PARTY.md](THIRD_PARTY.md).

*padlink no está afiliado a Nintendo. "Nintendo", "Switch" y "Pro Controller" son marcas de
sus dueños.*
