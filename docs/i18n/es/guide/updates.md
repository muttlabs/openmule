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

**Ajustes → General → Guardar una copia** te da un archivo ZIP con tu identidad, créditos, servidores,
lista de archivos compartidos, estadísticas y ajustes. **Restaurar una copia**, en este ordenador o en
uno nuevo, la pone en su sitio la próxima vez que arranque openmule; lo que sustituye se guarda en una
carpeta `replaced-…` junto a tus datos.

No incluye las descargas: para conservarlas también, cierra openmule y copia la carpeta de datos entera.

No des tus copias a nadie: quien tenga tu identidad puede usar tus créditos, y los ajustes contienen tus
tokens de acceso. No uses la misma identidad en dos ordenadores a la vez.

## Desinstalar

Al desinstalar, la carpeta de datos se queda donde está. Bórrala a mano para eliminarlo todo,
después de sacar las descargas que quieras conservar.
