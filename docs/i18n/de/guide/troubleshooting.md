# Problemlösung

Die Seite **Netzwerk** sagt, was nicht stimmt und wie du es behebst, und zeigt das Protokoll.

## Ich habe eine Low ID

Siehe [Eine High ID bekommen](high-id.md). Wenn du die Ports gerade erst geöffnet hast, trenne die
Verbindung zum Server und verbinde dich neu.

## Downloads starten nicht

- *In Warteschlange* ist normal: Jede Quelle bedient nur wenige gleichzeitig.
- Ohne Quellen ist die Datei vielleicht zu selten. Lass sie stehen: In ein paar Tagen können welche
  auftauchen.
- Prüfe, ob du mit einem Server und mit Kad verbunden bist.

## Es ist langsam

- Hol dir eine High ID und teile mehr.
- Begrenze den Upload nicht zu stark: Davon hängen deine Credits ab.
- Mehrere Downloads gleichzeitig nutzen deine Leitung besser als einer.

## Es verbindet sich mit keinem Server

Server kommen und gehen. Probiere unter **Netzwerk** einen anderen, oder lade die Liste neu, indem
du ihre URL hinzufügst. Kad funktioniert ohne Server.

## Die Weboberfläche öffnet sich nicht

- Normalerweise antwortet der Dienst nur auf seinem eigenen Gerät. Siehe
  [Fernzugriff](remote-access.md).
- Prüfe, dass nichts anderes Port 4680 nutzt.

## Ich habe das Zugriffstoken verloren

Es ist `api_token` in der `openmule.toml` im [Datenordner](updates.md). Du kannst es dort ändern und
neu starten.

## Docker kann keine Dateien schreiben

Die eingebundenen Ordner müssen dem Benutzer des Containers gehören. Siehe [Docker](docker.md).

## Ein Video läuft nicht im Browser

Installiere `ffmpeg` auf dem Gerät, auf dem openmule läuft. Siehe
[Abspielen und Vorschau](playing.md).

## Es meldet, dass schon eine andere Instanz läuft

Zwei openmule auf demselben Computer können nicht dieselben Ports oder denselben Datenordner nutzen.
Findet die Desktop-App ein laufendes, verbindet sie sich damit.

## Ein Problem melden

Sieh dir die [offenen Issues](https://github.com/muttlabs/openmule/issues) an und eröffne eins, wenn
deins fehlt. Nenne dein System, die Version (**Einstellungen → Allgemein**) und was im Protokoll
steht. Entferne daraus, was du nicht veröffentlichen willst, etwa IP-Adressen. Für Sicherheitslücken
gilt die [Sicherheitsrichtlinie](../../../../SECURITY.md).
