# Descargas

## Añadir

Pega enlaces `ed2k://` en cualquier parte de la ventana, descarga desde una
[búsqueda](searching.md) o abre una colección de eMule con **Biblioteca → Importar colección**.
Si ya habías terminado o cancelado ese archivo, openmule pregunta antes.

## ¿Por qué no descarga?

Selecciona una descarga para ver sus partes y sus fuentes. Los estados habituales:

| Estado | Significado |
|---|---|
| Buscando fuentes | todavía no se ha encontrado a nadie que tenga el archivo |
| En cola | estás haciendo cola en una fuente; es lo normal |
| Te está enviando | la fuente te está enviando datos |
| No tiene nada nuevo | la fuente no tiene ninguna parte que te falte |
| Inaccesible | la fuente no responde; openmule lo intenta más tarde |

Lo que ayuda: una [ID alta](high-id.md), compartir más y elegir archivos con más fuentes.

## Orden y prioridad

- **Prioridad**: las descargas en *Alta* van antes que las demás. *Automática* da preferencia a
  los archivos que tiene poca gente.
- **En orden, para previsualizar**: baja primero el principio y el final, y luego el resto en orden,
  para poder [reproducirlo](playing.md) antes de que termine.
- **Qué partes descargar primero**, en Ajustes → Compartir y carpetas, vale para todas
  las descargas. Por defecto termina las partes empezadas y luego toma las más raras.

## Categorías

Créalas en **Ajustes → Compartir y carpetas → Categorías**. Cada una puede enviar sus
archivos terminados a su propia carpeta, que también se comparte. Aparecen en el menú de la
izquierda; pon una descarga en una desde sus detalles.

## Varias a la vez

Marca las casillas de la izquierda, o usa Ctrl+clic (Cmd+clic en un Mac) para una más y Mayús+clic
para un rango. Los botones de arriba, o el botón derecho, actúan entonces sobre todas.

| Tecla | Hace |
|---|---|
| Ctrl+K, ⌘K | ir al cuadro de arriba |
| ↑ ↓ | mover la selección; con Mayús, ampliarla |
| Ctrl+A, ⌘A | seleccionar todo |
| P | pausar o reanudar |
| Supr | cancelar |
| Esc | quitar la selección |

## Errores en los datos

Cada parte se comprueba al llegar. Si una está dañada, openmule localiza el bloque malo y vuelve a
bajar solo ese bloque. A los clientes que siguen enviando datos malos se les bloquea.
