# Reproducir y previsualizar

Cuando usas openmule desde un navegador, puedes ver y escuchar sin bajar el archivo a tu
dispositivo. En el equipo donde están los archivos, la aplicación de escritorio los abre con tus
programas de siempre.

## Vídeos y música

Elige **Reproducir** en un archivo de **Biblioteca** o de **Transferencias**. Funciona mientras se
descarga: activa *En orden, para previsualizar* para que llegue antes el principio.

- Lo que tu navegador sabe reproducir se envía tal cual. Lo demás (AVI, WMV, MKV con sonido AC-3 o
  DTS…) se convierte al vuelo con `ffmpeg`. La imagen de Docker lo incluye; con el servicio,
  instálalo de modo que esté en el `PATH`.
- Convertir solo el sonido cuesta poco. Convertir la imagen necesita un procesador razonablemente
  rápido.
- Los archivos de más de diez minutos siguen donde los dejaste en ese navegador, y el siguiente
  episodio o canción de la carpeta empieza solo.
- Si hay varias pistas de audio, puedes elegir cuál.

## Subtítulos

El reproductor muestra los subtítulos de texto que lleva el vídeo, y los archivos `.srt` y `.vtt`
que estén a su lado con el mismo nombre (`Film.srt`, `Film.es.srt`). Los subtítulos en imagen, como
los de DVD y Blu-ray, no se muestran.

## Otros archivos

**Vista previa** muestra imágenes, PDF, texto y los nombres que hay dentro de los ZIP y RAR. Los
detalles de un vídeo enseñan unos fotogramas, su resolución y los idiomas de su sonido y sus
subtítulos.

Para verlo en una tele o en VLC, usa un enlace temporal: mira
[Biblioteca y compartir](library.md).

Un token de acceso que solo puede mirar no puede abrir archivos.
