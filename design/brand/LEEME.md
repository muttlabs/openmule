# openmule · Brío

Abre muestra.png para comparar las firmas y el icono a 72, 48, 32, 24 y 16 px. El nombre claro u oscuro indica el fondo de destino. Negro y blanco indican el color de la silueta.

## Identidad
- Usa svg/firma-claro.svg sobre fondos claros y svg/firma-oscuro.svg sobre oscuros. Las letras son trazados. Los PDF son vectoriales en RGB. Los PNG se nombran por su anchura en píxeles.
- Mantén la orientación hacia la derecha y el ojo transparente. Reserva alrededor de la marca al menos un cuarto de la altura del icono. Por debajo de 140 px de ancho de firma, usa solo el símbolo. Mínimo recomendado de 16 px.
- Escribe openmule en minúsculas. La firma usa Bricolage Grotesque de peso 720 con espaciado ajustado. Para el texto de interfaz conserva Instrument Sans. La fuente web incluida se distribuye con su licencia OFL.
- En claro, símbolo #0E7C7B y texto #1B2230 sobre #EEF1F4. En oscuro, símbolo #5AE0CF y texto #EEF1F4 sobre #121722. Reserva el violeta y el ámbar para Kad y la cola.

## Aplicación
- Tauri utiliza icon.png e icon.ico en apps/desktop/icons. Los equivalentes de escritorio/ llevan una base oscura. Para empaquetar en macOS, incorpora mac/openmule.icns a la lista bundle.icon con la ruta correspondiente. La carpeta iconset contiene los originales de macOS.
- Linux incluye la estructura hicolor para instalar bajo share/icons. El identificador de icono es openmule.
- Bandeja de macOS con openmuleTemplate.png y su versión @2x en modo plantilla. Para Linux usa openmule-symbolic.svg en temas compatibles. En Windows selecciona el ICO según el fondo de la barra. Para integración mediante PNG usa png/icono-*/ al tamaño del sistema.
- Web incluye un favicon SVG adaptativo, un ICO de respaldo y recursos para instalación móvil. Copia los recursos a la raíz pública y añade las etiquetas de head.html al encabezado. Ajusta las rutas relativas si la aplicación se sirve desde rutas anidadas. Si ya hay un manifiesto, integra solo los iconos en él.
- Comunidad incluye avatar para Docker Hub o GitHub, vista previa social de 1200 × 630, vista previa GitHub de 1280 × 640 y cabecera de 1500 × 500.
