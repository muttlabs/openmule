# Aplicación de escritorio

La aplicación de escritorio lo lleva todo: la instalas y listo. Descárgala de la página de
[versiones](https://github.com/muttlabs/openmule/releases). Las versiones como `0.2.0-rc.1` son de
prueba; elige la última normal, salvo que quieras ayudar a probar.

Los instaladores no están firmados con certificados de pago de Apple o Microsoft, que cuestan
cientos de dólares al año, así que tu sistema te pide confirmar el primer arranque.

## Windows

Windows 10 y 11.

1. Descarga `openmule_<version>_x64-setup.exe`, o `_arm64-setup.exe` para equipos Arm. También hay
   un `.msi` para x64, pensado para instalaciones administradas.
2. Ejecútalo. Si SmartScreen dice *Windows protegió su PC*, pulsa **Más información** y luego
   **Ejecutar de todas formas**.
3. Permite openmule en el Firewall de Windows cuando lo pregunte, en redes privadas y públicas,
   para que otros usuarios puedan llegar hasta ti.

El instalador añade Microsoft Edge WebView2 si falta.

## macOS

1. Descarga `openmule_<version>_aarch64.dmg` para Apple silicon (M1 y posteriores) o `_x64.dmg`
   para Intel.
2. Ábrelo y arrastra **openmule** a **Aplicaciones**.
3. Abre openmule. macOS dice que no puede verificar al desarrollador: pulsa **OK**, ve a
   **Ajustes del Sistema → Privacidad y seguridad**, baja y pulsa **Abrir igualmente**.

Solo se hace una vez. Si macOS dice que la aplicación *está dañada y no puede abrirse*, ejecuta
esto en Terminal y vuelve a abrirla:

```sh
xattr -dr com.apple.quarantine /Applications/openmule.app
```

## Linux

| Formato | Para | Instalación |
|---|---|---|
| `.AppImage` | cualquier distribución | `chmod +x openmule_*.AppImage` y ejecutarlo |
| `.deb` | Debian, Ubuntu, Mint… | `sudo apt install ./openmule_*.deb` |
| `.rpm` | Fedora, openSUSE… | `sudo dnf install ./openmule-*.rpm` |

La aplicación necesita WebKitGTK 4.1; los paquetes `.deb` y `.rpm` lo instalan.

## Cerrar y salir

Al cerrar la ventana, openmule sigue en la bandeja del sistema (la barra de menús en macOS), así
que las descargas continúan. Para pararlo, elige **Salir** en el menú de la bandeja.

Tras el primer arranque, los enlaces `ed2k://` que pulses en el navegador se abren en openmule.

En **Ajustes → General** puedes hacer que openmule se abra solo al iniciar sesión, en la bandeja, y que
el ordenador no se duerma mientras se transfieren archivos.

Siguiente: [Primeros pasos](first-steps.md).
