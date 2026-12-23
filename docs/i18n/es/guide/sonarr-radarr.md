# Sonarr y Radarr

[Sonarr](https://sonarr.tv) y [Radarr](https://radarr.video) pueden buscar en eD2K y Kad a través de
openmule e importar lo que descarga. Para ellos, openmule parece un indexador Torznab y un cliente
de descargas aria2.

## Configurarlo

Primero crea un token en **Ajustes → Acceso remoto**, con los permisos *Usar (descargar, buscar…)*. Después, en cada programa:

1. **Settings → Download Clients → + → Aria2**

   | Campo | Valor |
   |---|---|
   | Host, Port | donde está openmule, `4680` |
   | XML RPC Path | `/rpc/sonarr` en Sonarr, `/rpc/radarr` en Radarr |
   | Secret Token | el token |

2. **Settings → Indexers → + → Torznab**

   | Campo | Valor |
   |---|---|
   | URL | `http://<openmule>:4680/torznab` |
   | API Path | `/api` |
   | API Key | el token |
   | Download Client (ajustes avanzados) | el del paso 1 |

**No dejes vacío *Download Client*** si también usas un cliente de torrents. Para Sonarr y Radarr, los
resultados de openmule son torrents: pueden mandarlos a ese cliente, donde nunca empiezan. Elige
también el cliente de torrents en tus otros indexadores, porque openmule rechaza los torrents.

## Carpetas

Los programas buscan los archivos terminados en la ruta que les da openmule. Con Docker, monta la
carpeta de descargas terminadas de openmule en la misma ruta en todos los contenedores, o añade un
*Remote Path Mapping*.

Si esa carpeta y la biblioteca están en el mismo disco, y el programa ve las dos dentro de una sola
carpeta montada, la importación no ocupa más espacio (es un enlace duro). Si no, es una segunda
copia.

## Qué esperar

- Las colas de eD2K son lentas. Funciona mejor junto a otras fuentes, y con títulos antiguos o
  raros.
- Una búsqueda tarda hasta 40 segundos por cada título que tenga la serie o la película.
- Los nombres como `Temporada 1 Capitulo 2` se convierten en `Title S01E02 …` cuando está claro que
  son el episodio pedido. Las películas sin año en el nombre salen en la lista, pero los programas
  no las aceptan.
- Las descargas van a una categoría con el nombre del programa, que puede tener su carpeta. Siguen
  compartidas después de importarlas.
- Si una descarga no recibe nada en tres días, se da por perdida y el programa busca otra. openmule
  la cancela si no tenía nada y, si tenía algo, la pausa.
- eD2K no tiene una lista de archivos nuevos. En su lugar se usan los resultados de tus
  [búsquedas guardadas](searching.md).

## Si algo no funciona

- **openmule no sale en la búsqueda interactiva.** No basta con el cliente de descargas: añade también
  el indexador (paso 2), con *Enable Interactive Search* activado.
- **El indexador está, pero no encuentra nada.** Comprueba que openmule está conectado y busca el mismo
  título en openmule. Los programas usan el título que conocen, a menudo el inglés. Se descartan los
  archivos cuyo nombre no deja claro qué episodio son, y los que parecen falsos.
- **La descarga no está en openmule.** Mira en **Todas**: **Activas** solo muestra lo que está recibiendo
  datos en ese momento. Si no está, seguramente fue a tu cliente de torrents: elige el *Download Client*
  en el indexador, quita la descarga del otro cliente y vuelve a pedirla.
- **Una descarga empezada en openmule no sale en *Activity*.** Los programas solo ven lo que han pedido
  ellos. Cuando termine, usa su *Manual Import*.
- **Termina pero no se importa.** El programa no ve el archivo en esa ruta: mira [Carpetas](#carpetas).
