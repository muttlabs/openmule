# Actualizaciones y tus datos

## Actualizar

openmule busca una versión nueva una vez al día y avisa en la barra de abajo. No se instala nada
sin ti.

- **Aplicación de escritorio**: pulsa el aviso. openmule descarga la versión nueva, comprueba su
  firma, la instala y se reinicia. Tus descargas continúan.
- **Servicio**: sustituye los archivos por los del archivo nuevo y reinícialo.
- **Docker**: descarga la imagen nueva y vuelve a crear el contenedor. Mira [Docker](docker.md).

**Ajustes → General** muestra la versión que tienes. Las versiones de prueba (`-rc`) solo se
ofrecen si ya usas una. Para no comprobarlo, desactiva *Avisarme cuando salga una versión nueva*.

## Dónde están tus datos

| Sistema | Carpeta |
|---|---|
| Windows | `%APPDATA%\openmule` |
| macOS | `~/Library/Application Support/openmule` |
| Linux | `~/.config/openmule`, o `$XDG_CONFIG_HOME/openmule` |
| Docker | `/config` |

Contiene tus ajustes (`openmule.toml`), identidad, créditos, lista de servidores y lista de
archivos compartidos. Las carpetas `Temp` e `Incoming`, con tus descargas, también están ahí si no
las has movido.

## Copias de seguridad

Cierra openmule y copia la carpeta entera. Lo que no se puede volver a crear es `userhash.dat` y
`cryptkey.dat` (tu identidad) y `clients.met` (los créditos que otros se han ganado contigo). No los
des a nadie: quien tenga tu identidad puede usar tus créditos.

## Desinstalar

Al desinstalar, la carpeta de datos se queda donde está. Bórrala a mano para eliminarlo todo,
después de sacar las descargas que quieras conservar.
