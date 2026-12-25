# Redes, VPN y velocidad

openmule usa dos redes a la vez: **eD2K**, con servidores, y **Kad**, sin ellos.

## Servidores

openmule descarga una lista de servidores en el primer arranque y se conecta a uno. En
**Red** puedes conectarte a otro, o añadir uno por su dirección o una lista entera por la URL
de su `server.met`. También puedes pegar un enlace `ed2k://|server|…`.

Cuidado con las listas de sitios desconocidos: algunos servidores espían o anuncian falsos.

## Kad

Se conecta solo y no necesita nada de ti. Si no encuentra contactos, revisa
*URL de arranque de Kad (nodes.dat)* en **Ajustes → Avanzado**.

## Puertos

TCP 4662 y UDP 4672 por defecto. Puedes cambiarlos en **Ajustes → Red y puertos**, o
pedir *Puertos aleatorios nuevos en cada inicio*, que necesita un router que abra los puertos solo. El
símbolo ↻ marca los ajustes que necesitan un reinicio.

## Ofuscación

*Ocultar mi tráfico a filtros simples* está activado por defecto y funciona como en eMule y aMule.
Evita que algunos proveedores te ralenticen; no te hace anónimo. *Hablar solo con clientes que ocultan su tráfico* rechaza a todos los demás, así que tendrás menos fuentes.

## VPN

Escribe la dirección IPv4 de la VPN en *Dirección de red que usar*. Todo el tráfico de eD2K y Kad
pasa entonces por ella. Si la VPN se cae, openmule lo para todo en vez de usar tu conexión normal,
y sigue cuando la dirección vuelve.

## Proxy

*Proxy* admite direcciones `socks5://` y `http://`, con `user:password@` si hace falta. Solo cubre
TCP: Kad y el resto del tráfico UDP van directos. Para tener privacidad, usa una VPN.

## IPv6

Activado por defecto, salvo con un proxy o una dirección de red fija. Ayuda sobre todo con una ID
baja.

- openmule también pide al router que abra los puertos para IPv6. Si el router no puede, permítelos
  en su cortafuegos IPv6.
- Tu dirección IPv6 solo se da a los demás cuando se sabe que funciona. Se cambia en
  *Compartir mi dirección IPv6*.
- Los servidores y la propia Kad siguen usando IPv4.

## Otros equipos en casa

Con *Buscar openmule en mi red local* activado en los dos, dos equipos descargan uno del otro a
toda velocidad, sin usar tu conexión a internet, tus límites ni la cola. Los demás ven que usas
openmule, no lo que compartes. Usa el puerto UDP 5353.

## Velocidad

En **Ajustes → Ancho de banda** puedes elegir un ajuste preparado o tus propios límites; `0`
significa sin límite. Si la navegación va lenta con openmule en marcha, limita la subida a un 80 %
de lo que da tu conexión.

Guarda los límites como perfil, por ejemplo *Noche*, y cambia de perfil desde la barra de arriba.

Más abajo, **Horario** cambia de perfil por sí solo: *Noche* de 23:00 a 08:00, o *Trabajo* los días
laborables. El resto del tiempo valen tus límites de siempre, y un perfil que elijas en la barra de
arriba se mantiene hasta el siguiente cambio del horario.
