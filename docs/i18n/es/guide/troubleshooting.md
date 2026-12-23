# Solución de problemas

La página **Red** dice qué va mal y cómo arreglarlo, y muestra el registro.

## Tengo ID baja

Mira [Conseguir una ID alta](high-id.md). Si acabas de abrir los puertos, desconéctate del servidor
y vuelve a conectarte.

## Las descargas no empiezan

- *En cola* es normal: cada fuente atiende a unas pocas personas a la vez.
- Si no hay fuentes, puede que el archivo sea muy raro. Déjalo ahí: pueden aparecer en unos días.
- Comprueba que estás conectado a un servidor y a Kad.

## Va lento

- Consigue una ID alta y comparte más.
- No limites demasiado la subida: tus créditos dependen de ella.
- Varias descargas a la vez aprovechan mejor tu conexión que una sola.

## No se conecta a ningún servidor

Los servidores vienen y van. Prueba otro en **Red**, o vuelve a descargar la lista añadiendo
su URL. Kad funciona sin servidores.

## La interfaz web no se abre

- Por defecto, el servicio solo responde en su propio equipo. Mira
  [Acceso remoto](remote-access.md).
- Comprueba que nada más usa el puerto 4680.

## He perdido el token de acceso

Es `api_token` en `openmule.toml`, en la [carpeta de datos](updates.md). Puedes cambiarlo ahí y
reiniciar.

## Docker no puede escribir archivos

El usuario del contenedor tiene que ser el dueño de las carpetas montadas. Mira
[Docker](docker.md).

## Un vídeo no se reproduce en el navegador

Instala `ffmpeg` en el equipo donde funciona openmule. Mira
[Reproducir y previsualizar](playing.md).

## Dice que hay otra instancia en marcha

Dos openmule en el mismo equipo no pueden usar los mismos puertos ni la misma carpeta de datos. Si
la aplicación de escritorio encuentra uno ya en marcha, se conecta a él.

## Informar de un problema

Mira las [incidencias abiertas](https://github.com/muttlabs/openmule/issues) y abre una si la tuya no
está. Di tu sistema, la versión (**Ajustes → General**) y lo que dice el registro. Quita del
registro lo que no quieras publicar, como direcciones IP. Los problemas de seguridad van por la
[política de seguridad](../../../../SECURITY.md).
