// Spanish. Keys are the English texts used with t().
export default {
  // Navigation and top bar
  Transfers: "Transferencias",
  Search: "Buscar",
  Library: "Biblioteca",
  Network: "Red",
  Statistics: "Estadísticas",
  Settings: "Ajustes",
  Menu: "Menú",
  "Paste an ed2k link, or type to search…": "Pega un enlace ed2k o escribe para buscar…",
  "Add a link or search": "Añadir un enlace o buscar",
  "Pause all downloads": "Pausar todas las descargas",
  "All downloads paused": "Todas las descargas en pausa",
  "Switch theme": "Cambiar tema",
  "Theme: {theme}": "Tema: {theme}",
  "Connection profile": "Perfil de conexión",
  "Custom limits": "Límites personalizados",
  "Using “{name}”": "Usando «{name}»",
  "Daemon unreachable": "openmule no responde",
  "openmule {v} is out": "Ya está openmule {v}",
  "{n} files shared": "{n} archivos compartidos",
  "1 file shared": "1 archivo compartido",
  "eD2K High ID": "eD2K ID alta",
  "eD2K Low ID": "eD2K ID baja",
  "eD2K connecting": "eD2K conectando",
  "eD2K offline": "eD2K desconectado",
  "Kad firewalled": "Kad tras cortafuegos",
  "Kad open": "Kad abierto",
  "Kad connecting": "Kad conectando",
  // Login
  "Cannot reach openmule at {url}. Check that it is running, or connect to another one.":
    "No se puede contactar con openmule en {url}. Comprueba que está en marcha o conéctate a otro.",
  "This openmule needs an access token. Find it in its openmule.toml (api_token) or in its log on first start.":
    "Este openmule necesita un token de acceso. Está en su openmule.toml (api_token) o en su registro al arrancar por primera vez.",
  Address: "Dirección",
  "Same as this page (e.g. http://nas.local:4680)": "La de esta página (p. ej. http://nas.local:4680)",
  "Leave empty to use this page's address.": "Déjalo vacío para usar la dirección de esta página.",
  "Access token": "Token de acceso",
  Connect: "Conectar",
  // First-run assistant
  "Loading…": "Cargando…",
  "Welcome to openmule": "Te damos la bienvenida a openmule",
  "A few questions and you are ready to share on the eD2K and Kad networks.":
    "Unas pocas preguntas y podrás compartir en las redes eD2K y Kad.",
  "Your name on the network": "Tu nombre en la red",
  "Skip setup": "Saltar",
  Next: "Siguiente",
  Back: "Atrás",
  Skip: "Omitir",
  Finish: "Terminar",
  Import: "Importar",
  "All set": "Todo listo",
  "Coming from eMule or aMule?": "¿Vienes de eMule o aMule?",
  "Bring your credits, servers, already hashed files, shared folders and unfinished downloads. Close the other client first.":
    "Trae tus créditos, servidores, archivos ya analizados, carpetas compartidas y descargas a medias. Cierra antes el otro programa.",
  "Keep my identity (others keep the credits they gave me; needs a restart)":
    "Mantener mi identidad (los demás conservan los créditos que me dieron; requiere reiniciar)",
  "Move my unfinished downloads here": "Traer aquí mis descargas a medias",
  "No eMule or aMule profile found on this computer.": "No se ha encontrado ningún perfil de eMule o aMule en este equipo.",
  "Imported {credits} credits, {servers} servers, {known} known files, {dirs} shared folders and {downloads} downloads.":
    "Importados {credits} créditos, {servers} servidores, {known} archivos conocidos, {dirs} carpetas compartidas y {downloads} descargas.",
  "Restart openmule when you finish to use your old identity.": "Reinicia openmule al terminar para usar tu identidad anterior.",
  "Your folders": "Tus carpetas",
  "Finished downloads go to": "Las descargas terminadas van a",
  "Folders to share (one per line, optional)": "Carpetas para compartir (una por línea, opcional)",
  "Sharing earns credits, so others let you download sooner. Avoid sharing your whole home folder.":
    "Compartir da créditos, así los demás te dejan descargar antes. No compartas toda tu carpeta personal.",
  Reachability: "Accesibilidad",
  "Others reach you faster with open ports (a High ID). openmule asks your router to open them (UPnP, PCP or NAT-PMP).":
    "Los demás te encuentran antes con los puertos abiertos (ID alta). openmule pide al router que los abra (UPnP, PCP o NAT-PMP).",
  "Open ports on the router automatically": "Abrir los puertos del router automáticamente",
  "Ports: TCP {tcp}, UDP {udp}.": "Puertos: TCP {tcp}, UDP {udp}.",
  "If you stay on Low ID, forward these ports on your router; the Network page explains how.":
    "Si sigues con ID baja, redirige estos puertos en el router; la página Red explica cómo.",
  // Settings
  Language: "Idioma",
  "Import from eMule or aMule…": "Importar de eMule o aMule…",
} satisfies Record<string, string>;
