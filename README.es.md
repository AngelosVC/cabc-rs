# cabc-rs

[![Pruebas en Rust](https://github.com/AngelosVC/cabc-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/AngelosVC/cabc-rs/actions/workflows/ci.yml)
[Descargar beta.2](https://github.com/AngelosVC/cabc-rs/releases/tag/v0.1.0-beta.2) · [Cambios](CHANGELOG.md) · [Contribuir](CONTRIBUTING.md) · [Seguridad](SECURITY.md)

[English](README.md) · Linux x86-64 · GPL-3.0-or-later · Beta

Regula la retroiluminación del portátil según el contenido. Las escenas oscuras
reducen el brillo y las claras lo devuelven hacia el nivel manual. No requiere
sensor ambiental ni modifica el contraste de la imagen.

## Compatibilidad

- **GNOME 51 Wayland:** extensión incluida. Probada en una sesión virtual de
  GNOME 51.2 con blanco, negro, gris, rojo y una pantalla mitad blanca y mitad
  negra. Mide el monitor principal.
- **X11:** XRandR 1.5 y formato BGRX de 32 bits. Lectura comprobada en un
  servidor X anidado. Usa el monitor principal o el primero activo.
- **Sway e Hyprland:** integración experimental con `grim` y `timeout` de GNU.
  Mide todas las salidas juntas. Solo se ha probado el lector de PPM.
- **KDE Plasma Wayland:** pendiente. XWayland no permite medir todo el escritorio.

Requiere systemd de usuario, D-Bus, permisos de logind para `SetBrightness` y
un dispositivo en `/sys/class/backlight`. No requiere sudo. Si hay varios,
selecciona uno mediante `device`. No controla monitores externos por DDC/CI.

## Instalar desde Releases sin compilar

Verifica la suma SHA-256 del instalador con `SHA256SUMS`. Elige un solo
método. Una instalación de usuario tiene prioridad sobre los archivos del
sistema; retírala antes de pasar a pacman.

**CachyOS / Arch actualizado:**

```sh
sudo pacman -U ./cabc-rs-bin-0.1.0beta2-1-x86_64.pkg.tar.zst
```

Usa `/usr/bin/cabc-rs` en las comprobaciones siguientes. Para desinstalar
este paquete, detén el servicio, desactiva la extensión y ejecuta
`sudo pacman -R cabc-rs-bin`.

**Linux x86-64 con glibc 2.39 o posterior y systemd:**

```sh
tar -xzf cabc-rs-0.1.0-beta.2-linux-x86_64.tar.gz
cd cabc-rs-0.1.0-beta.2
./install.sh
```

Ambos incluyen la extensión para GNOME. El ZIP independiente sirve para
actualizar solo la extensión. Continúa con el inicio de sesión y las pruebas.

## Opcional: compilar desde el código fuente

Usa Rust estable actualizado y Cargo. Revisa la extensión: se ejecuta dentro
de GNOME Shell. Desde la raíz del repositorio:

```sh
sh install.sh --gnome
```

Fuera de GNOME usa `sh install.sh`. El instalador no inicia el servicio.

## Activar la integración y comprobar el funcionamiento

El instalador de usuario verifica GNOME Shell 51 antes de instalar la extensión.
En X11 omite su instalación automática. En GNOME 51 Wayland, tras cerrar sesión
y volver a entrar, ejecuta:

```sh
gnome-extensions enable cabc-rs@cabc-rs.local
```

En cualquier entorno compatible, antes de iniciar el servicio:

```sh
~/.local/bin/cabc-rs doctor
~/.local/bin/cabc-rs sample 5
```

Alterna ventanas claras y oscuras. Deberías ver valores entre 0 y 255.
Estos comandos no escriben el brillo. Solo `sample` requiere detener el servicio.
Con el servicio activo, `doctor` consulta su estado sin tomar otra muestra.

## Diagnóstico y actualización

`~/.local/bin/cabc-rs status` muestra la versión en ejecución y los segundos
desde la última comprobación. Si no hay un ciclo correcto reciente, devuelve
un código distinto de cero. `locked-or-inactive` indica una pausa por bloqueo
o inactividad y `retrying` indica un fallo. Tras actualizar con el mismo método,
ejecuta `systemctl --user daemon-reload` y, si ya estaba habilitado,
`systemctl --user restart cabc-rs.service`. La extensión de la beta.1 sigue igual.

## Activación opcional

Detén y deshabilita primero otros reguladores por contenido. `run` comprueba
al arrancar si `cabc-native.service` o `cabc4l.service` están activos y se
niega a competir con ellos. No impide que otro programa arranque después.
Desactiva cualquier extensión anterior que oculte indicadores de captura:
puede ocultar también los de otras aplicaciones.

Elige un brillo cómodo con fondo blanco y ejecuta:

```sh
systemctl --user enable --now cabc-rs.service
systemctl --user status cabc-rs.service
journalctl --user -u cabc-rs.service -f
```

Si tu compositor no inicia `graphical-session.target` o no exporta el entorno
a systemd, usa `~/.local/bin/cabc-rs run` desde el inicio automático del
escritorio. Para detenerlo usa `systemctl --user disable --now cabc-rs.service`
o finaliza el proceso en primer plano. Se conserva el último brillo.
`sh uninstall.sh` retira los archivos instalados y conserva tus preferencias.

## Ajustes y privacidad

Copia [config.example.toml](config.example.toml) a `~/.config/cabc-rs/config.toml`
y reinicia el servicio si quieres cambiar los valores. La primera lectura
adopta el brillo existente. Cada 2 s se compara la luminosidad con la referencia.
Si cambia más de 12 puntos, el objetivo es `nivel manual × (0.35 + 0.65 × luma / 255)`.
El cambio mínimo es el 3 % del máximo; la transición dura un segundo en cuatro
pasos. Antes de cada escritura se comprueba el brillo. Un cambio externo detectado
interrumpe la transición y se adopta en la siguiente muestra. Otros gestores
de energía también pueden provocar esa detección. Las diferencias de hasta
el 0,01 % del rango se consideran redondeo, salvo cambios desde o hacia cero.
En `~/.local/state/cabc-rs/` se guardan el nivel manual y el último brillo
por dispositivo. Al reiniciar se recupera la referencia solo si el brillo sigue
igual. No se guarda la luminosidad ni la imagen.

El servicio consulta el estado de bloqueo y actividad de logind. Si una muestra
falla, suspende los ajustes y reintenta. Tras tres ciclos fallidos reconstruye
las conexiones y el método de captura, con esperas de 5 a 60 s. El bloqueo de
sesión no cuenta como fallo. Si el bucle se atasca durante 150 s, systemd
reinicia el proceso. Revisa el registro si no responde.
En GNOME la extensión procesa en memoria una imagen de hasta 192 píxeles por el
lado largo. Solo envía el promedio por D-Bus. No usa ScreenCast, portal ni
oculta indicadores. Otro programa de la misma cuenta podría adquirir el nombre
de cliente si está libre. Desactivar la extensión retira esa interfaz.
X11 lee una imagen completa en RAM y `grim` usa un proceso externo sujeto a los
permisos e indicadores del compositor. Ninguna integración guarda imágenes en
archivos ni las transmite por red.

Consulta las [pruebas](README.md#development) y las [mediciones](BENCHMARKS.md).
El panel real respondió a las transiciones. Falta validar el escritorio habitual,
el consumo de batería, la suspensión y el escalado fraccionario.
