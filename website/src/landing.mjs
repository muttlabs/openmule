// The landing page's texts. English is the key, as in the app's own translations.
const TEXTS = {
  es: {
    "openmule: the eD2K and Kad client, rebuilt for today":
      "openmule: el cliente eD2K y Kad, reconstruido para hoy",
    "A free, open-source client for the eD2K and Kad networks. Shares files with eMule and aMule users, with no ads, toolbars or telemetry.":
      "Un cliente libre y gratuito para las redes eD2K y Kad. Comparte archivos con los usuarios de eMule y aMule, sin anuncios, barras de herramientas ni telemetría.",
    "Main":
      "Principal",
    "Features":
      "Funciones",
    "Download":
      "Descargar",
    "Docs":
      "Documentación",
    "Free and open source":
      "Libre y gratuito",
    "The eD2K and Kad client, *rebuilt* for today.":
      "El cliente eD2K y Kad, *reconstruido* para hoy.",
    "Shares files with everyone already on eMule and aMule. Written from scratch in Rust, with no ads, toolbars or telemetry.":
      "Comparte archivos con todos los que ya usan eMule y aMule. Escrito desde cero en Rust, sin anuncios, barras de herramientas ni telemetría.",
    "Download openmule":
      "Descargar openmule",
    "Download for {os}":
      "Descargar para {os}",
    "All platforms":
      "Todas las plataformas",
    "openmule's transfers view: downloads with progress, speed and sources, and the details of the selected download":
      "La vista de transferencias de openmule: descargas con su progreso, velocidad y fuentes, y los detalles de la seleccionada",
    "AICH repaired part 0":
      "AICH reparó la parte 0",
    "Only the bad block was fetched again":
      "Solo se volvió a bajar el bloque dañado",
    "HIGH ID":
      "ID ALTA",
    "Ports opened with UPnP":
      "Puertos abiertos con UPnP",
    "Peers can reach you directly":
      "Los demás llegan a ti directamente",
    "How downloads are checked":
      "Cómo se comprueban las descargas",
    "Every part checked against its hash":
      "Cada parte se comprueba con su hash",
    "Bad blocks found and fetched again":
      "Los bloques dañados se localizan y se vuelven a bajar",
    "Everything the classic clients did. Done right.":
      "Todo lo que hacían los clientes clásicos. Bien hecho.",
    "Fully compatible with eMule and aMule: source exchange, credits, secure identification, obfuscation and Kad buddies.":
      "Totalmente compatible con eMule y aMule: intercambio de fuentes, créditos, identificación segura, ofuscación y buddies de Kad.",
    "Both networks at once":
      "Las dos redes a la vez",
    "eD2K servers and the serverless Kad network, searched and used for sources together.":
      "Servidores eD2K y la red Kad, sin servidores: se busca y se obtienen fuentes en ambas a la vez.",
    "Your client linked to eD2K servers and to Kad peers":
      "Tu cliente conectado a servidores eD2K y a nodos Kad",
    "server":
      "servidor",
    "you":
      "tú",
    "Downloads that repair themselves":
      "Descargas que se reparan solas",
    "Corrupt data is pinned to the exact block with AICH and fetched again. Peers that keep sending bad data are banned.":
      "AICH localiza el bloque exacto que llegó dañado y se vuelve a bajar. A quien sigue enviando datos malos se le bloquea.",
    "Gets a High ID for you":
      "Te consigue una ID alta",
    "Opens its ports with UPnP, PCP or NAT-PMP, and explains in plain words when that is not possible.":
      "Abre sus puertos con UPnP, PCP o NAT-PMP, y lo explica con palabras sencillas cuando no se puede.",
    "Move over in one step":
      "Cámbiate en un paso",
    "Credits, servers, hashed files, shared folders and unfinished downloads come with you.":
      "Créditos, servidores, archivos analizados, carpetas compartidas y descargas a medias se vienen contigo.",
    "Remote control":
      "Control remoto",
    "A REST API with scoped tokens, and an MCP server so AI assistants can search and download for you.":
      "Una API REST con tokens de permisos limitados, y un servidor MCP para que los asistentes de IA busquen y descarguen por ti.",
    "Watch while it downloads":
      "Míralo mientras se descarga",
    "Plays videos and music in the browser, with subtitles, and goes on to the next episode by itself.":
      "Reproduce vídeos y música en el navegador, con subtítulos, y pasa solo al siguiente episodio.",
    "Works with Sonarr and Radarr":
      "Funciona con Sonarr y Radarr",
    "They search both networks through openmule and import what it downloads.":
      "Buscan en las dos redes a través de openmule e importan lo que descarga.",
    "Tells you when it's done":
      "Te avisa cuando termina",
    "Messages to your phone through ntfy, Telegram or a webhook.":
      "Mensajes a tu móvil por ntfy, Telegram o un webhook.",
    "Speaks your language":
      "Habla tu idioma",
    "14 languages, right to left included, plus light and dark themes.":
      "14 idiomas, también de derecha a izquierda, y temas claro y oscuro.",
    "Runs where you need it":
      "Funciona donde lo necesites",
    "The same engine on your desk, on a server or on a NAS.":
      "El mismo motor en tu escritorio, en un servidor o en un NAS.",
    "10 and 11 · x64, Arm64":
      "10 y 11 · x64, Arm64",
    "Apple silicon and Intel":
      "Apple silicon e Intel",
    "Server and NAS":
      "Servidor y NAS",
    "openmuled, Docker, web UI":
      "openmuled, Docker, interfaz web",
    "The builds are not signed with paid Apple or Microsoft certificates, so your system asks once before the first launch.":
      "Los programas no están firmados con certificados de pago de Apple o Microsoft, así que tu sistema pregunta una vez antes del primer arranque.",
    "How to open it":
      "Cómo abrirlo",
    "On a server in one line":
      "En un servidor con una línea",
    "A small image for amd64, arm64 and armv7. The web UI works from any browser, phones included.":
      "Una imagen pequeña para amd64, arm64 y armv7. La interfaz web funciona en cualquier navegador, también en el móvil.",
    "Read the install guide →":
      "Leer la guía de instalación →",
    "Made in the open":
      "Hecho a la vista de todos",
    "Report bugs, translate, or send a pull request. openmule builds on the work of the eMule and aMule projects.":
      "Informa de errores, traduce o envía un pull request. openmule se apoya en el trabajo de los proyectos eMule y aMule.",
    "Contribute on GitHub":
      "Contribuir en GitHub",
    "Help translate":
      "Ayudar a traducir",
    "A *MuttLabs* project":
      "Un proyecto de *MuttLabs*",
    "This site counts page views, without cookies or anything that identifies you.":
      "Este sitio cuenta las páginas vistas, sin cookies ni nada que te identifique.",
    "Footer":
      "Pie de página",
    "Releases":
      "Versiones",
    "Security":
      "Seguridad",
    "Code of conduct":
      "Código de conducta",
    "Language":
      "Idioma",
  },
  fr: {
    "openmule: the eD2K and Kad client, rebuilt for today":
      "openmule : le client eD2K et Kad, repensé pour aujourd’hui",
    "A free, open-source client for the eD2K and Kad networks. Shares files with eMule and aMule users, with no ads, toolbars or telemetry.":
      "Un client libre et gratuit pour les réseaux eD2K et Kad. Partage des fichiers avec les utilisateurs d’eMule et d’aMule, sans publicité, barres d’outils ni télémétrie.",
    "Main":
      "Principal",
    "Features":
      "Fonctions",
    "Download":
      "Télécharger",
    "Docs":
      "Documentation",
    "Free and open source":
      "Libre et gratuit",
    "The eD2K and Kad client, *rebuilt* for today.":
      "Le client eD2K et Kad, *repensé* pour aujourd’hui.",
    "Shares files with everyone already on eMule and aMule. Written from scratch in Rust, with no ads, toolbars or telemetry.":
      "Partage des fichiers avec tous ceux qui utilisent déjà eMule et aMule. Écrit de zéro en Rust, sans publicité, barres d’outils ni télémétrie.",
    "Download openmule":
      "Télécharger openmule",
    "Download for {os}":
      "Télécharger pour {os}",
    "All platforms":
      "Toutes les plateformes",
    "openmule's transfers view: downloads with progress, speed and sources, and the details of the selected download":
      "La vue des transferts d’openmule : téléchargements avec progression, vitesse et sources, et les détails de celui qui est sélectionné",
    "AICH repaired part 0":
      "AICH a réparé la partie 0",
    "Only the bad block was fetched again":
      "Seul le bloc abîmé a été repris",
    "HIGH ID":
      "HIGH ID",
    "Ports opened with UPnP":
      "Ports ouverts avec UPnP",
    "Peers can reach you directly":
      "Les autres vous joignent directement",
    "How downloads are checked":
      "Comment les téléchargements sont vérifiés",
    "Every part checked against its hash":
      "Chaque partie vérifiée avec son hachage",
    "Bad blocks found and fetched again":
      "Blocs abîmés repérés et repris",
    "Everything the classic clients did. Done right.":
      "Tout ce que faisaient les clients classiques. En bien fait.",
    "Fully compatible with eMule and aMule: source exchange, credits, secure identification, obfuscation and Kad buddies.":
      "Entièrement compatible avec eMule et aMule : échange de sources, crédits, identification sécurisée, obfuscation et buddies Kad.",
    "Both networks at once":
      "Les deux réseaux à la fois",
    "eD2K servers and the serverless Kad network, searched and used for sources together.":
      "Les serveurs eD2K et le réseau Kad, sans serveur : recherches et sources viennent des deux ensemble.",
    "Your client linked to eD2K servers and to Kad peers":
      "Votre client relié à des serveurs eD2K et à des nœuds Kad",
    "server":
      "serveur",
    "you":
      "vous",
    "Downloads that repair themselves":
      "Des téléchargements qui se réparent seuls",
    "Corrupt data is pinned to the exact block with AICH and fetched again. Peers that keep sending bad data are banned.":
      "AICH repère le bloc exact qui est abîmé, et il est repris. Ceux qui continuent d’envoyer de mauvaises données sont bannis.",
    "Gets a High ID for you":
      "Vous obtient un High ID",
    "Opens its ports with UPnP, PCP or NAT-PMP, and explains in plain words when that is not possible.":
      "Ouvre ses ports avec UPnP, PCP ou NAT-PMP, et explique simplement quand ce n’est pas possible.",
    "Move over in one step":
      "Changez en une étape",
    "Credits, servers, hashed files, shared folders and unfinished downloads come with you.":
      "Crédits, serveurs, fichiers hachés, dossiers partagés et téléchargements inachevés vous suivent.",
    "Remote control":
      "Contrôle à distance",
    "A REST API with scoped tokens, and an MCP server so AI assistants can search and download for you.":
      "Une API REST avec des jetons aux droits limités, et un serveur MCP pour que les assistants IA cherchent et téléchargent pour vous.",
    "Watch while it downloads":
      "Regardez pendant le téléchargement",
    "Plays videos and music in the browser, with subtitles, and goes on to the next episode by itself.":
      "Lit les vidéos et la musique dans le navigateur, avec les sous-titres, et passe seul à l’épisode suivant.",
    "Works with Sonarr and Radarr":
      "Fonctionne avec Sonarr et Radarr",
    "They search both networks through openmule and import what it downloads.":
      "Ils cherchent sur les deux réseaux à travers openmule et importent ce qu’il télécharge.",
    "Tells you when it's done":
      "Vous prévient quand c’est fini",
    "Messages to your phone through ntfy, Telegram or a webhook.":
      "Des messages sur votre téléphone par ntfy, Telegram ou un webhook.",
    "Speaks your language":
      "Parle votre langue",
    "14 languages, right to left included, plus light and dark themes.":
      "14 langues, y compris de droite à gauche, et des thèmes clair et sombre.",
    "Runs where you need it":
      "Fonctionne là où il vous le faut",
    "The same engine on your desk, on a server or on a NAS.":
      "Le même moteur sur votre bureau, sur un serveur ou sur un NAS.",
    "10 and 11 · x64, Arm64":
      "10 et 11 · x64, Arm64",
    "Apple silicon and Intel":
      "Apple silicon et Intel",
    "Server and NAS":
      "Serveur et NAS",
    "openmuled, Docker, web UI":
      "openmuled, Docker, interface web",
    "The builds are not signed with paid Apple or Microsoft certificates, so your system asks once before the first launch.":
      "Les programmes ne sont pas signés avec les certificats payants d’Apple ou de Microsoft : votre système demande donc une fois avant le premier lancement.",
    "How to open it":
      "Comment l’ouvrir",
    "On a server in one line":
      "Sur un serveur en une ligne",
    "A small image for amd64, arm64 and armv7. The web UI works from any browser, phones included.":
      "Une petite image pour amd64, arm64 et armv7. L’interface web marche dans tout navigateur, téléphones compris.",
    "Read the install guide →":
      "Lire le guide d’installation →",
    "Made in the open":
      "Développé au grand jour",
    "Report bugs, translate, or send a pull request. openmule builds on the work of the eMule and aMule projects.":
      "Signalez des bugs, traduisez ou envoyez une pull request. openmule s’appuie sur le travail des projets eMule et aMule.",
    "Contribute on GitHub":
      "Contribuer sur GitHub",
    "Help translate":
      "Aider à traduire",
    "A *MuttLabs* project":
      "Un projet de *MuttLabs*",
    "This site counts page views, without cookies or anything that identifies you.":
      "Ce site compte les pages vues, sans cookies ni rien qui vous identifie.",
    "Footer":
      "Pied de page",
    "Releases":
      "Versions",
    "Security":
      "Sécurité",
    "Code of conduct":
      "Code de conduite",
    "Language":
      "Langue",
  },
  de: {
    "openmule: the eD2K and Kad client, rebuilt for today":
      "openmule: der eD2K- und Kad-Client, neu gebaut für heute",
    "A free, open-source client for the eD2K and Kad networks. Shares files with eMule and aMule users, with no ads, toolbars or telemetry.":
      "Ein freier, quelloffener Client für die Netze eD2K und Kad. Tauscht Dateien mit Nutzern von eMule und aMule, ohne Werbung, Toolbars oder Telemetrie.",
    "Main":
      "Hauptmenü",
    "Features":
      "Funktionen",
    "Download":
      "Herunterladen",
    "Docs":
      "Dokumentation",
    "Free and open source":
      "Frei und quelloffen",
    "The eD2K and Kad client, *rebuilt* for today.":
      "Der eD2K- und Kad-Client, *neu gebaut* für heute.",
    "Shares files with everyone already on eMule and aMule. Written from scratch in Rust, with no ads, toolbars or telemetry.":
      "Tauscht Dateien mit allen, die schon eMule und aMule nutzen. Von Grund auf in Rust geschrieben, ohne Werbung, Toolbars oder Telemetrie.",
    "Download openmule":
      "openmule herunterladen",
    "Download for {os}":
      "Für {os} herunterladen",
    "All platforms":
      "Alle Plattformen",
    "openmule's transfers view: downloads with progress, speed and sources, and the details of the selected download":
      "Die Übertragungen in openmule: Downloads mit Fortschritt, Tempo und Quellen, und die Details des ausgewählten Downloads",
    "AICH repaired part 0":
      "AICH hat Teil 0 repariert",
    "Only the bad block was fetched again":
      "Nur der fehlerhafte Block wurde neu geladen",
    "HIGH ID":
      "HIGH ID",
    "Ports opened with UPnP":
      "Ports mit UPnP geöffnet",
    "Peers can reach you directly":
      "Andere erreichen dich direkt",
    "How downloads are checked":
      "Wie Downloads geprüft werden",
    "Every part checked against its hash":
      "Jeder Teil wird mit seinem Hash geprüft",
    "Bad blocks found and fetched again":
      "Fehlerhafte Blöcke gefunden und neu geladen",
    "Everything the classic clients did. Done right.":
      "Alles, was die Klassiker konnten. Richtig gemacht.",
    "Fully compatible with eMule and aMule: source exchange, credits, secure identification, obfuscation and Kad buddies.":
      "Voll kompatibel mit eMule und aMule: Quellenaustausch, Credits, sichere Identifizierung, Verschleierung und Kad-Buddys.",
    "Both networks at once":
      "Beide Netze gleichzeitig",
    "eD2K servers and the serverless Kad network, searched and used for sources together.":
      "eD2K-Server und das serverlose Kad-Netz: Suche und Quellen kommen aus beiden zugleich.",
    "Your client linked to eD2K servers and to Kad peers":
      "Dein Client, verbunden mit eD2K-Servern und Kad-Knoten",
    "server":
      "Server",
    "you":
      "du",
    "Downloads that repair themselves":
      "Downloads, die sich selbst reparieren",
    "Corrupt data is pinned to the exact block with AICH and fetched again. Peers that keep sending bad data are banned.":
      "AICH findet genau den beschädigten Block, und er wird neu geladen. Wer weiter schlechte Daten schickt, wird gesperrt.",
    "Gets a High ID for you":
      "Besorgt dir eine High ID",
    "Opens its ports with UPnP, PCP or NAT-PMP, and explains in plain words when that is not possible.":
      "Öffnet seine Ports mit UPnP, PCP oder NAT-PMP und erklärt verständlich, wenn das nicht geht.",
    "Move over in one step":
      "Umsteigen in einem Schritt",
    "Credits, servers, hashed files, shared folders and unfinished downloads come with you.":
      "Credits, Server, gehashte Dateien, freigegebene Ordner und unfertige Downloads kommen mit.",
    "Remote control":
      "Fernsteuerung",
    "A REST API with scoped tokens, and an MCP server so AI assistants can search and download for you.":
      "Eine REST-API mit Tokens für begrenzte Rechte und ein MCP-Server, damit KI-Assistenten für dich suchen und laden.",
    "Watch while it downloads":
      "Ansehen, während es lädt",
    "Plays videos and music in the browser, with subtitles, and goes on to the next episode by itself.":
      "Spielt Videos und Musik im Browser ab, mit Untertiteln, und macht von selbst mit der nächsten Folge weiter.",
    "Works with Sonarr and Radarr":
      "Funktioniert mit Sonarr und Radarr",
    "They search both networks through openmule and import what it downloads.":
      "Sie suchen über openmule in beiden Netzwerken und importieren, was es lädt.",
    "Tells you when it's done":
      "Sagt Bescheid, wenn es fertig ist",
    "Messages to your phone through ntfy, Telegram or a webhook.":
      "Nachrichten auf dein Handy über ntfy, Telegram oder einen Webhook.",
    "Speaks your language":
      "Spricht deine Sprache",
    "14 languages, right to left included, plus light and dark themes.":
      "14 Sprachen, auch von rechts nach links, dazu helles und dunkles Design.",
    "Runs where you need it":
      "Läuft, wo du es brauchst",
    "The same engine on your desk, on a server or on a NAS.":
      "Dieselbe Technik auf dem Schreibtisch, auf einem Server oder auf einem NAS.",
    "10 and 11 · x64, Arm64":
      "10 und 11 · x64, Arm64",
    "Apple silicon and Intel":
      "Apple silicon und Intel",
    "Server and NAS":
      "Server und NAS",
    "openmuled, Docker, web UI":
      "openmuled, Docker, Weboberfläche",
    "The builds are not signed with paid Apple or Microsoft certificates, so your system asks once before the first launch.":
      "Die Programme sind nicht mit kostenpflichtigen Zertifikaten von Apple oder Microsoft signiert, daher fragt dein System vor dem ersten Start einmal nach.",
    "How to open it":
      "So öffnest du es",
    "On a server in one line":
      "Mit einer Zeile auf dem Server",
    "A small image for amd64, arm64 and armv7. The web UI works from any browser, phones included.":
      "Ein kleines Image für amd64, arm64 und armv7. Die Weboberfläche läuft in jedem Browser, auch auf dem Handy.",
    "Read the install guide →":
      "Zur Installationsanleitung →",
    "Made in the open":
      "Offen entwickelt",
    "Report bugs, translate, or send a pull request. openmule builds on the work of the eMule and aMule projects.":
      "Melde Fehler, übersetze oder schick einen Pull Request. openmule baut auf der Arbeit der Projekte eMule und aMule auf.",
    "Contribute on GitHub":
      "Auf GitHub mitmachen",
    "Help translate":
      "Beim Übersetzen helfen",
    "A *MuttLabs* project":
      "Ein Projekt von *MuttLabs*",
    "This site counts page views, without cookies or anything that identifies you.":
      "Diese Website zählt Seitenaufrufe, ohne Cookies und ohne etwas, das dich identifiziert.",
    "Footer":
      "Fußzeile",
    "Releases":
      "Versionen",
    "Security":
      "Sicherheit",
    "Code of conduct":
      "Verhaltenskodex",
    "Language":
      "Sprache",
  },
  it: {
    "openmule: the eD2K and Kad client, rebuilt for today":
      "openmule: il client eD2K e Kad, ricostruito per oggi",
    "A free, open-source client for the eD2K and Kad networks. Shares files with eMule and aMule users, with no ads, toolbars or telemetry.":
      "Un client libero e gratuito per le reti eD2K e Kad. Condivide file con gli utenti di eMule e aMule, senza pubblicità, toolbar o telemetria.",
    "Main":
      "Principale",
    "Features":
      "Funzioni",
    "Download":
      "Scarica",
    "Docs":
      "Documentazione",
    "Free and open source":
      "Libero e gratuito",
    "The eD2K and Kad client, *rebuilt* for today.":
      "Il client eD2K e Kad, *ricostruito* per oggi.",
    "Shares files with everyone already on eMule and aMule. Written from scratch in Rust, with no ads, toolbars or telemetry.":
      "Condivide file con tutti quelli che usano già eMule e aMule. Scritto da zero in Rust, senza pubblicità, toolbar o telemetria.",
    "Download openmule":
      "Scarica openmule",
    "Download for {os}":
      "Scarica per {os}",
    "All platforms":
      "Tutte le piattaforme",
    "openmule's transfers view: downloads with progress, speed and sources, and the details of the selected download":
      "La vista dei trasferimenti di openmule: download con avanzamento, velocità e fonti, e i dettagli di quello selezionato",
    "AICH repaired part 0":
      "AICH ha riparato la parte 0",
    "Only the bad block was fetched again":
      "È stato riscaricato solo il blocco danneggiato",
    "HIGH ID":
      "HIGH ID",
    "Ports opened with UPnP":
      "Porte aperte con UPnP",
    "Peers can reach you directly":
      "Gli altri ti raggiungono direttamente",
    "How downloads are checked":
      "Come vengono controllati i download",
    "Every part checked against its hash":
      "Ogni parte controllata con il suo hash",
    "Bad blocks found and fetched again":
      "Blocchi danneggiati trovati e riscaricati",
    "Everything the classic clients did. Done right.":
      "Tutto quello che facevano i client classici. Fatto bene.",
    "Fully compatible with eMule and aMule: source exchange, credits, secure identification, obfuscation and Kad buddies.":
      "Pienamente compatibile con eMule e aMule: scambio di fonti, crediti, identificazione sicura, offuscamento e buddy Kad.",
    "Both networks at once":
      "Entrambe le reti insieme",
    "eD2K servers and the serverless Kad network, searched and used for sources together.":
      "I server eD2K e la rete Kad, senza server: ricerche e fonti arrivano da entrambe insieme.",
    "Your client linked to eD2K servers and to Kad peers":
      "Il tuo client collegato a server eD2K e a nodi Kad",
    "server":
      "server",
    "you":
      "tu",
    "Downloads that repair themselves":
      "Download che si riparano da soli",
    "Corrupt data is pinned to the exact block with AICH and fetched again. Peers that keep sending bad data are banned.":
      "AICH individua il blocco esatto danneggiato, che viene riscaricato. Chi continua a inviare dati errati viene bloccato.",
    "Gets a High ID for you":
      "Ti fa avere un High ID",
    "Opens its ports with UPnP, PCP or NAT-PMP, and explains in plain words when that is not possible.":
      "Apre le sue porte con UPnP, PCP o NAT-PMP, e spiega con parole semplici quando non è possibile.",
    "Move over in one step":
      "Passa a openmule in un solo passo",
    "Credits, servers, hashed files, shared folders and unfinished downloads come with you.":
      "Crediti, server, file indicizzati, cartelle condivise e download incompleti vengono con te.",
    "Remote control":
      "Controllo remoto",
    "A REST API with scoped tokens, and an MCP server so AI assistants can search and download for you.":
      "Un’API REST con token dai permessi limitati, e un server MCP perché gli assistenti IA cerchino e scarichino per te.",
    "Watch while it downloads":
      "Guarda mentre scarica",
    "Plays videos and music in the browser, with subtitles, and goes on to the next episode by itself.":
      "Riproduce video e musica nel browser, con i sottotitoli, e passa da solo all’episodio successivo.",
    "Works with Sonarr and Radarr":
      "Funziona con Sonarr e Radarr",
    "They search both networks through openmule and import what it downloads.":
      "Cercano su entrambe le reti attraverso openmule e importano quello che scarica.",
    "Tells you when it's done":
      "Ti avvisa quando ha finito",
    "Messages to your phone through ntfy, Telegram or a webhook.":
      "Messaggi sul telefono con ntfy, Telegram o un webhook.",
    "Speaks your language":
      "Parla la tua lingua",
    "14 languages, right to left included, plus light and dark themes.":
      "14 lingue, anche da destra a sinistra, e temi chiaro e scuro.",
    "Runs where you need it":
      "Funziona dove ti serve",
    "The same engine on your desk, on a server or on a NAS.":
      "Lo stesso motore sulla tua scrivania, su un server o su un NAS.",
    "10 and 11 · x64, Arm64":
      "10 e 11 · x64, Arm64",
    "Apple silicon and Intel":
      "Apple silicon e Intel",
    "Server and NAS":
      "Server e NAS",
    "openmuled, Docker, web UI":
      "openmuled, Docker, interfaccia web",
    "The builds are not signed with paid Apple or Microsoft certificates, so your system asks once before the first launch.":
      "I programmi non sono firmati con i certificati a pagamento di Apple o Microsoft, quindi il sistema chiede una volta prima del primo avvio.",
    "How to open it":
      "Come aprirlo",
    "On a server in one line":
      "Su un server con una riga",
    "A small image for amd64, arm64 and armv7. The web UI works from any browser, phones included.":
      "Una piccola immagine per amd64, arm64 e armv7. L’interfaccia web funziona in ogni browser, telefoni compresi.",
    "Read the install guide →":
      "Leggi la guida all’installazione →",
    "Made in the open":
      "Sviluppato alla luce del sole",
    "Report bugs, translate, or send a pull request. openmule builds on the work of the eMule and aMule projects.":
      "Segnala errori, traduci o invia una pull request. openmule si basa sul lavoro dei progetti eMule e aMule.",
    "Contribute on GitHub":
      "Contribuisci su GitHub",
    "Help translate":
      "Aiuta a tradurre",
    "A *MuttLabs* project":
      "Un progetto di *MuttLabs*",
    "This site counts page views, without cookies or anything that identifies you.":
      "Questo sito conta le pagine visualizzate, senza cookie né altro che ti identifichi.",
    "Footer":
      "Piè di pagina",
    "Releases":
      "Versioni",
    "Security":
      "Sicurezza",
    "Code of conduct":
      "Codice di condotta",
    "Language":
      "Lingua",
  },
  pt: {
    "openmule: the eD2K and Kad client, rebuilt for today":
      "openmule: o cliente eD2K e Kad, refeito para hoje",
    "A free, open-source client for the eD2K and Kad networks. Shares files with eMule and aMule users, with no ads, toolbars or telemetry.":
      "Um cliente livre e gratuito para as redes eD2K e Kad. Compartilha arquivos com usuários do eMule e do aMule, sem anúncios, barras de ferramentas nem telemetria.",
    "Main":
      "Principal",
    "Features":
      "Recursos",
    "Download":
      "Baixar",
    "Docs":
      "Documentação",
    "Free and open source":
      "Livre e gratuito",
    "The eD2K and Kad client, *rebuilt* for today.":
      "O cliente eD2K e Kad, *refeito* para hoje.",
    "Shares files with everyone already on eMule and aMule. Written from scratch in Rust, with no ads, toolbars or telemetry.":
      "Compartilha arquivos com todos que já usam o eMule e o aMule. Escrito do zero em Rust, sem anúncios, barras de ferramentas nem telemetria.",
    "Download openmule":
      "Baixar o openmule",
    "Download for {os}":
      "Baixar para {os}",
    "All platforms":
      "Todas as plataformas",
    "openmule's transfers view: downloads with progress, speed and sources, and the details of the selected download":
      "A tela de transferências do openmule: downloads com progresso, velocidade e fontes, e os detalhes do selecionado",
    "AICH repaired part 0":
      "O AICH reparou a parte 0",
    "Only the bad block was fetched again":
      "Só o bloco danificado foi baixado de novo",
    "HIGH ID":
      "HIGH ID",
    "Ports opened with UPnP":
      "Portas abertas com UPnP",
    "Peers can reach you directly":
      "Os outros chegam a você diretamente",
    "How downloads are checked":
      "Como os downloads são conferidos",
    "Every part checked against its hash":
      "Cada parte conferida com seu hash",
    "Bad blocks found and fetched again":
      "Blocos danificados localizados e baixados de novo",
    "Everything the classic clients did. Done right.":
      "Tudo o que os clientes clássicos faziam. Bem feito.",
    "Fully compatible with eMule and aMule: source exchange, credits, secure identification, obfuscation and Kad buddies.":
      "Totalmente compatível com o eMule e o aMule: troca de fontes, créditos, identificação segura, ofuscação e buddies da Kad.",
    "Both networks at once":
      "As duas redes ao mesmo tempo",
    "eD2K servers and the serverless Kad network, searched and used for sources together.":
      "Servidores eD2K e a rede Kad, sem servidores: buscas e fontes vêm das duas juntas.",
    "Your client linked to eD2K servers and to Kad peers":
      "Seu cliente ligado a servidores eD2K e a nós da Kad",
    "server":
      "servidor",
    "you":
      "você",
    "Downloads that repair themselves":
      "Downloads que se consertam sozinhos",
    "Corrupt data is pinned to the exact block with AICH and fetched again. Peers that keep sending bad data are banned.":
      "O AICH localiza o bloco exato que veio danificado, e ele é baixado de novo. Quem continua enviando dados ruins é bloqueado.",
    "Gets a High ID for you":
      "Consegue um High ID para você",
    "Opens its ports with UPnP, PCP or NAT-PMP, and explains in plain words when that is not possible.":
      "Abre suas portas com UPnP, PCP ou NAT-PMP, e explica com palavras simples quando não dá.",
    "Move over in one step":
      "Mude em um passo",
    "Credits, servers, hashed files, shared folders and unfinished downloads come with you.":
      "Créditos, servidores, arquivos processados, pastas compartilhadas e downloads incompletos vêm com você.",
    "Remote control":
      "Controle remoto",
    "A REST API with scoped tokens, and an MCP server so AI assistants can search and download for you.":
      "Uma API REST com tokens de permissões limitadas, e um servidor MCP para que assistentes de IA busquem e baixem por você.",
    "Watch while it downloads":
      "Assista enquanto baixa",
    "Plays videos and music in the browser, with subtitles, and goes on to the next episode by itself.":
      "Reproduz vídeos e música no navegador, com legendas, e passa sozinho para o próximo episódio.",
    "Works with Sonarr and Radarr":
      "Funciona com Sonarr e Radarr",
    "They search both networks through openmule and import what it downloads.":
      "Eles buscam nas duas redes pelo openmule e importam o que ele baixa.",
    "Tells you when it's done":
      "Avisa quando termina",
    "Messages to your phone through ntfy, Telegram or a webhook.":
      "Mensagens no seu celular por ntfy, Telegram ou um webhook.",
    "Speaks your language":
      "Fala a sua língua",
    "14 languages, right to left included, plus light and dark themes.":
      "14 idiomas, inclusive da direita para a esquerda, e temas claro e escuro.",
    "Runs where you need it":
      "Roda onde você precisar",
    "The same engine on your desk, on a server or on a NAS.":
      "O mesmo motor na sua mesa, em um servidor ou em um NAS.",
    "10 and 11 · x64, Arm64":
      "10 e 11 · x64, Arm64",
    "Apple silicon and Intel":
      "Apple silicon e Intel",
    "Server and NAS":
      "Servidor e NAS",
    "openmuled, Docker, web UI":
      "openmuled, Docker, interface web",
    "The builds are not signed with paid Apple or Microsoft certificates, so your system asks once before the first launch.":
      "Os programas não são assinados com certificados pagos da Apple ou da Microsoft, então o sistema pergunta uma vez antes da primeira abertura.",
    "How to open it":
      "Como abrir",
    "On a server in one line":
      "Em um servidor com uma linha",
    "A small image for amd64, arm64 and armv7. The web UI works from any browser, phones included.":
      "Uma imagem pequena para amd64, arm64 e armv7. A interface web funciona em qualquer navegador, inclusive no celular.",
    "Read the install guide →":
      "Ler o guia de instalação →",
    "Made in the open":
      "Feito às claras",
    "Report bugs, translate, or send a pull request. openmule builds on the work of the eMule and aMule projects.":
      "Relate erros, traduza ou envie um pull request. O openmule se apoia no trabalho dos projetos eMule e aMule.",
    "Contribute on GitHub":
      "Contribuir no GitHub",
    "Help translate":
      "Ajudar a traduzir",
    "A *MuttLabs* project":
      "Um projeto da *MuttLabs*",
    "This site counts page views, without cookies or anything that identifies you.":
      "Este site conta as visualizações de página, sem cookies nem nada que identifique você.",
    "Footer":
      "Rodapé",
    "Releases":
      "Versões",
    "Security":
      "Segurança",
    "Code of conduct":
      "Código de conduta",
    "Language":
      "Idioma",
  },
  zh: {
    "openmule: the eD2K and Kad client, rebuilt for today":
      "openmule：为今天重新打造的 eD2K 和 Kad 客户端",
    "A free, open-source client for the eD2K and Kad networks. Shares files with eMule and aMule users, with no ads, toolbars or telemetry.":
      "免费开源的 eD2K 和 Kad 网络客户端。与 eMule 和 aMule 用户共享文件，没有广告、工具栏或遥测。",
    "Main":
      "主菜单",
    "Features":
      "功能",
    "Download":
      "下载",
    "Docs":
      "文档",
    "Free and open source":
      "免费开源",
    "The eD2K and Kad client, *rebuilt* for today.":
      "为今天*重新打造*的 eD2K 和 Kad 客户端。",
    "Shares files with everyone already on eMule and aMule. Written from scratch in Rust, with no ads, toolbars or telemetry.":
      "与所有正在使用 eMule 和 aMule 的人共享文件。用 Rust 从零编写，没有广告、工具栏或遥测。",
    "Download openmule":
      "下载 openmule",
    "Download for {os}":
      "下载 {os} 版",
    "All platforms":
      "所有平台",
    "openmule's transfers view: downloads with progress, speed and sources, and the details of the selected download":
      "openmule 的传输界面：带进度、速度和来源的下载，以及所选下载的详情",
    "AICH repaired part 0":
      "AICH 修复了分块 0",
    "Only the bad block was fetched again":
      "只重新下载了损坏的数据块",
    "HIGH ID":
      "高 ID",
    "Ports opened with UPnP":
      "已通过 UPnP 打开端口",
    "Peers can reach you directly":
      "其他用户可以直接连接你",
    "How downloads are checked":
      "如何检查下载",
    "Every part checked against its hash":
      "每个分块都用哈希校验",
    "Bad blocks found and fetched again":
      "找出坏块并重新下载",
    "Everything the classic clients did. Done right.":
      "经典客户端的全部功能，做得更好。",
    "Fully compatible with eMule and aMule: source exchange, credits, secure identification, obfuscation and Kad buddies.":
      "与 eMule 和 aMule 完全兼容：来源交换、积分、安全身份验证、混淆和 Kad 伙伴。",
    "Both networks at once":
      "同时使用两个网络",
    "eD2K servers and the serverless Kad network, searched and used for sources together.":
      "eD2K 服务器和无服务器的 Kad 网络，一起搜索，一起寻找来源。",
    "Your client linked to eD2K servers and to Kad peers":
      "你的客户端连接到 eD2K 服务器和 Kad 节点",
    "server":
      "服务器",
    "you":
      "你",
    "Downloads that repair themselves":
      "会自我修复的下载",
    "Corrupt data is pinned to the exact block with AICH and fetched again. Peers that keep sending bad data are banned.":
      "AICH 精确定位损坏的数据块并重新下载。持续发送坏数据的用户会被封禁。",
    "Gets a High ID for you":
      "帮你获得高 ID",
    "Opens its ports with UPnP, PCP or NAT-PMP, and explains in plain words when that is not possible.":
      "通过 UPnP、PCP 或 NAT-PMP 打开端口，无法打开时用通俗的话说明原因。",
    "Move over in one step":
      "一步完成迁移",
    "Credits, servers, hashed files, shared folders and unfinished downloads come with you.":
      "积分、服务器、已计算哈希的文件、共享文件夹和未完成的下载都会一起带过来。",
    "Remote control":
      "远程控制",
    "A REST API with scoped tokens, and an MCP server so AI assistants can search and download for you.":
      "带有限权限令牌的 REST API，以及 MCP 服务器，让 AI 助手替你搜索和下载。",
    "Watch while it downloads":
      "边下载边观看",
    "Plays videos and music in the browser, with subtitles, and goes on to the next episode by itself.":
      "在浏览器中播放视频和音乐，支持字幕，并自动播放下一集。",
    "Works with Sonarr and Radarr":
      "支持 Sonarr 和 Radarr",
    "They search both networks through openmule and import what it downloads.":
      "它们通过 openmule 搜索两个网络，并导入它下载的内容。",
    "Tells you when it's done":
      "完成时通知你",
    "Messages to your phone through ntfy, Telegram or a webhook.":
      "通过 ntfy、Telegram 或 webhook 向你的手机发送消息。",
    "Speaks your language":
      "会说你的语言",
    "14 languages, right to left included, plus light and dark themes.":
      "14 种语言，包括从右到左书写的语言，还有浅色和深色主题。",
    "Runs where you need it":
      "在你需要的地方运行",
    "The same engine on your desk, on a server or on a NAS.":
      "桌面、服务器或 NAS，使用同一个引擎。",
    "10 and 11 · x64, Arm64":
      "10 和 11 · x64、Arm64",
    "Apple silicon and Intel":
      "Apple 芯片和 Intel",
    "Server and NAS":
      "服务器和 NAS",
    "openmuled, Docker, web UI":
      "openmuled、Docker、网页界面",
    "The builds are not signed with paid Apple or Microsoft certificates, so your system asks once before the first launch.":
      "程序没有使用 Apple 或 Microsoft 的付费证书签名，所以系统会在第一次启动前询问一次。",
    "How to open it":
      "如何打开",
    "On a server in one line":
      "一行命令部署到服务器",
    "A small image for amd64, arm64 and armv7. The web UI works from any browser, phones included.":
      "适用于 amd64、arm64 和 armv7 的小巧镜像。网页界面可在任何浏览器中使用，包括手机。",
    "Read the install guide →":
      "阅读安装指南 →",
    "Made in the open":
      "公开开发",
    "Report bugs, translate, or send a pull request. openmule builds on the work of the eMule and aMule projects.":
      "报告错误、参与翻译或提交 pull request。openmule 建立在 eMule 和 aMule 项目的成果之上。",
    "Contribute on GitHub":
      "在 GitHub 上参与贡献",
    "Help translate":
      "帮助翻译",
    "A *MuttLabs* project":
      "*MuttLabs* 项目",
    "This site counts page views, without cookies or anything that identifies you.":
      "本网站仅统计页面浏览量，不使用 Cookie，也不收集任何可识别您身份的信息。",
    "Footer":
      "页脚",
    "Releases":
      "版本",
    "Security":
      "安全",
    "Code of conduct":
      "行为准则",
    "Language":
      "语言",
  },
};

/** Texts in `lang` (undefined = English). A missing one stops the build. */
export const translator = (lang) => (en) => {
  if (!lang) return en;
  const text = TEXTS[lang]?.[en];
  if (!text) throw new Error(`landing.mjs: no ${lang} text for "${en}"`);
  return text;
};
