# Conseguir una ID alta

Los demás solo pueden conectarse contigo si tus puertos están abiertos. En eD2K eso se llama **ID
alta**; en Kad, estar **abierto** en vez de tras un cortafuegos. Con una ID baja también descargas,
pero de menos fuentes y más despacio.

La barra de abajo y la página **Red** muestran cuál tienes.

## Qué hacer

1. **Deja que openmule abra los puertos.** *Abrir los puertos del router automáticamente* está activado
   por defecto, en **Ajustes → Red y puertos**. La mayoría de los routers domésticos lo
   admiten (UPnP, PCP o NAT-PMP), pero en algunos hay que activar UPnP.
2. **O ábrelos tú.** En la redirección de puertos de tu router, envía **TCP 4662** y **UDP 4672** al
   equipo donde funciona openmule. **Red** muestra los puertos en uso, por si los has
   cambiado.
3. **Permite openmule en el cortafuegos** del equipo.
4. **Vuelve a conectarte** al servidor: decide tu ID al conectar.

Con Docker, mira las notas de [su página](docker.md).

La página **Red** comprueba tu conexión y te dice qué hacer; **Probar otra vez** repite las pruebas. No
hace falta ningún servicio externo: el servidor y otros usuarios de Kad intentan llegar a tus puertos.

## Cuando no se puede

Algunos proveedores ponen a muchos clientes detrás de una sola dirección (CGNAT), y entonces no
sirve tocar el router.

openmule intenta atravesarla por sí solo, y con algunos proveedores consigue una ID alta. Cuando
llevas un rato con ID baja, pregunta a un servidor STUN público qué puerto te da el proveedor,
anuncia ese a las redes y mantiene abierta la conexión. El servidor STUN ve tu dirección IP y nada
más. Para evitarlo, desactiva *Atravesar la dirección compartida de mi proveedor* en
**Ajustes → Red y puertos**.

Si no basta, puedes pedir a tu proveedor una dirección IPv4 pública, o usar una VPN que
redirija puertos. Aparte de eso:

- **IPv6** funciona a menudo cuando IPv4 no. Está activado por defecto; mira
  [Redes, VPN y velocidad](network.md).
- **Conectar Low IDs entre sí** permite que dos usuarios con ID baja se alcancen con ayuda de
  un servidor o de Kad. Necesita Kad activado, funciona con la mayoría de los routers domésticos y
  es compatible con versiones recientes de otros clientes.
