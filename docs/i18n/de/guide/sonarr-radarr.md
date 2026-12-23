# Sonarr und Radarr

[Sonarr](https://sonarr.tv) und [Radarr](https://radarr.video) können über openmule in eD2K und Kad
suchen und importieren, was es lädt. Für sie sieht openmule aus wie ein Torznab-Indexer und ein
aria2-Downloadclient.

## Einrichten

Erstelle zuerst unter **Einstellungen → Fernzugriff** ein Token mit den Rechten *Nutzen (herunterladen, suchen…)*. Dann in jedem Programm:

1. **Settings → Download Clients → + → Aria2**

   | Feld | Wert |
   |---|---|
   | Host, Port | wo openmule läuft, `4680` |
   | XML RPC Path | `/rpc/sonarr` in Sonarr, `/rpc/radarr` in Radarr |
   | Secret Token | das Token |

2. **Settings → Indexers → + → Torznab**

   | Feld | Wert |
   |---|---|
   | URL | `http://<openmule>:4680/torznab` |
   | API Path | `/api` |
   | API Key | das Token |
   | Download Client (erweiterte Einstellungen) | der aus Schritt 1 |

**Lass *Download Client* nicht leer**, wenn du auch einen Torrent-Client nutzt. Für Sonarr und Radarr
sind die Ergebnisse von openmule Torrents: Sie schicken sie womöglich an diesen Client, wo sie nie
starten. Wähle auch bei deinen anderen Indexern den Torrent-Client, denn openmule lehnt Torrents ab.

## Ordner

Die Programme suchen fertige Dateien unter dem Pfad, den openmule nennt. Mit Docker binde den Ordner
für fertige Downloads von openmule in allen Containern unter demselben Pfad ein, oder lege ein
*Remote Path Mapping* an.

Liegen dieser Ordner und die Mediathek auf derselben Festplatte und sieht das Programm beide in einem
einzigen eingebundenen Ordner, braucht der Import keinen zusätzlichen Platz (es ist ein Hardlink).
Sonst ist es eine zweite Kopie.

## Was dich erwartet

- Die Schlangen bei eD2K sind langsam. Am besten klappt es neben anderen Quellen und bei alten oder
  seltenen Titeln.
- Eine Suche dauert bis zu 40 Sekunden für jeden Titel, den die Serie oder der Film hat.
- Namen wie `Temporada 1 Capitulo 2` werden zu `Title S01E02 …`, wenn es eindeutig die gewünschte
  Folge ist. Filme ohne Jahr im Namen werden gelistet, aber die Programme nehmen sie nicht.
- Downloads kommen in eine Kategorie mit dem Namen des Programms, die einen eigenen Ordner haben kann.
  Sie bleiben nach dem Import freigegeben.
- Ein Download, der drei Tage lang nichts bekommt, wird aufgegeben, und das Programm sucht einen
  anderen. openmule bricht ihn ab, wenn er noch nichts hatte, und hält ihn sonst an.
- eD2K hat keine Liste neuer Dateien. An ihre Stelle treten die Ergebnisse deiner
  [gespeicherten Suchen](searching.md).

## Wenn etwas nicht klappt

- **openmule fehlt in der interaktiven Suche.** Der Downloadclient allein reicht nicht: Füge auch den
  Indexer hinzu (Schritt 2), mit aktiviertem *Enable Interactive Search*.
- **Der Indexer ist da, findet aber nichts.** Prüfe, ob openmule verbunden ist, und suche in openmule nach
  demselben Titel. Die Programme verwenden den Titel, den sie kennen, oft den englischen. Dateien, deren
  Name die Folge nicht eindeutig nennt, werden ausgelassen, ebenso wahrscheinliche Fälschungen.
- **Der Download ist nicht in openmule.** Sieh unter **Alle** nach: **Aktiv** zeigt nur, was gerade Daten
  empfängt. Fehlt er auch dort, ging er wohl an deinen Torrent-Client: Wähle im Indexer den *Download
  Client*, entferne den Download aus dem anderen Client und fordere ihn neu an.
- **Ein in openmule gestarteter Download fehlt unter *Activity*.** Die Programme sehen nur, was sie selbst
  angefordert haben. Nutze ihren *Manual Import*, wenn er fertig ist.
- **Er wird fertig, aber nicht importiert.** Das Programm sieht die Datei unter diesem Pfad nicht: siehe
  [Ordner](#ordner).
