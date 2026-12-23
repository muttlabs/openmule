# Buscar

Escribe unas palabras en el cuadro de arriba de cualquier página, o en **Buscar**, y pulsa
Intro. openmule pregunta a los servidores eD2K y a Kad a la vez, y los resultados aparecen según
responden.

- Más fuentes significa una descarga más rápida.
- *Más resultados* pregunta más allá.
- ¿Pocos resultados o ninguno? Usa menos palabras, u otras: se buscan en los nombres de archivo.

## Filtros

Puedes elegir el tipo de archivo, el tamaño mínimo y máximo, la extensión, el mínimo de fuentes y
la red. *Solo con fuentes completas* y *Ocultar los que ya tengo* reducen la lista que ya tienes.

## Pestañas

Cada búsqueda se abre en su pestaña. Si repites la misma, se actualiza la suya. Ciérralas con la
**×**, con el botón central o con la tecla Supr. A partir de doce, las más antiguas se cierran
solas. Todas las ventanas conectadas al mismo openmule muestran las mismas pestañas.

## Probables falsos

openmule señala los resultados sospechosos y oculta los que parecen falsos:

- programas que se hacen pasar por un vídeo, una canción o un documento
- archivos demasiado pequeños para lo que dicen ser
- el mismo archivo compartido con nombres que no tienen que ver
- archivos que otros usuarios han valorado como falsos

Desmarca *Ocultar probables falsos* para verlos. Nada detecta todos los falsos: mira los comentarios en
los detalles de la descarga y ten cuidado con los programas.

## Búsquedas guardadas

*Guardar búsqueda* guarda una búsqueda y la repite cada 6 horas. openmule te avisa cuando aparecen
archivos que no te había enseñado antes, también en el [móvil](notifications.md) si quieres.

En `openmule.toml` puedes elegir cada cuánto, de 1 a 168 horas:

```toml
[[saved_searches]]
text = "debian netinst"
type = "Iso"          # opcional: Audio, Video, Image, Doc, Pro, Arc, Iso
min_size = 100000000  # opcional, en bytes
every_hours = 12
```
