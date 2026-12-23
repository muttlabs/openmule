# Acceso remoto

El servicio y la imagen de Docker ofrecen una interfaz web en el puerto 4680 que funciona en
ordenadores, tabletas y móviles. Con Docker ya está lista. El servicio solo responde en su propio
equipo mientras no digas lo contrario.

## Abrirlo a otros dispositivos

1. Pon la dirección `0.0.0.0:4680`: en **Ajustes → Acceso remoto**, con
   `api_bind = "0.0.0.0:4680"` en `openmule.toml` o con `OPENMULE_API_BIND`.
2. Reinicia openmule. Crea un token de acceso y lo escribe en el registro y en `openmule.toml`
   (`api_token`). También puedes poner el tuyo.
3. Abre `http://<host>:4680` en el otro dispositivo y escribe el token.

## Desde la aplicación de escritorio

La aplicación de escritorio puede controlar otro openmule: **Ajustes → Conexiones →
Otro openmule…**. Recuérdalo con un nombre, por ejemplo *NAS*, para ir y volver.

## Tokens de acceso

El token principal lo puede todo. En **Ajustes → Acceso remoto → Tokens de acceso** puedes
crear otros para cada persona, aplicación o panel, y revocarlos uno a uno:

| Permisos | Puede |
|---|---|
| Solo mirar | ver listas y estado, pero no abrir archivos |
| Usar (descargar, buscar…) | además, buscar, descargar, pausar, conectar y reproducir archivos |
| Todo | además, cambiar ajustes y tokens, y renombrar, mover o eliminar archivos |

Un token solo se muestra una vez, al crearlo.

## Fuera de casa

La interfaz web usa HTTP sin cifrar, así que no abras el puerto 4680 a internet. Usa una VPN hacia
tu red (WireGuard, Tailscale…) o un proxy inverso con HTTPS. Con
[Caddy](https://caddyserver.com) son tres líneas:

```
openmule.example.com {
    reverse_proxy 127.0.0.1:4680
}
```

Si usas un proxy, pon siempre un token de acceso: las peticiones del proxy vienen del mismo equipo.
