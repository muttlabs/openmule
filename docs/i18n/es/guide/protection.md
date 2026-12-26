# Protección

## Leechers

Los leechers toman sin dar, o hacen trampas para saltarse la cola. Con *Protegerme de los leechers*
activado (por defecto), openmule:

- bloquea durante dos horas a quienes cambian de identidad una y otra vez
- pasa al final de la cola a quienes piden sin parar, y los bloquea si siguen

Puedes añadir tus reglas en **Ajustes → Protección**. Cada una busca un texto en el nombre o
en el software del cliente y entonces lo bloquea, no le sube nunca o le sube el último. A los
equipos de tu red local no se les castiga nunca.

## Mensajes no deseados

*Filtrar mensajes de spam* descarta los mensajes de desconocidos que llevan enlaces web y los que
llegan en avalancha. *Solo mensajes de amigos* descarta todos los demás.

## Bloquear direcciones

openmule lee al arrancar un filtro de IP del archivo `ipfilter.dat` de la
[carpeta de datos](updates.md), con el mismo formato que eMule. También valen líneas IPv6:

```
001.002.003.000 - 001.002.003.255 , 000 , descripción
2001:db8::/32 , 000 , descripción
```

## Archivos peligrosos

- Los [probables falsos](searching.md) se ocultan en los resultados de búsqueda.
- openmule pregunta antes de abrir un programa que has descargado.
- *Preguntar antes de descargar otra vez un archivo* te avisa de los archivos que ya terminaste o cancelaste.

## Qué ven los demás

Estas redes son públicas. Los demás ven tu dirección IP, tu nombre en la red y los archivos que
compartes. La ofuscación solo oculta el tráfico a filtros simples. Si usas una VPN, mira
[cómo atar openmule a ella](network.md).
