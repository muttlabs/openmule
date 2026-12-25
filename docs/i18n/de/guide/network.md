# Netzwerke, VPN und Tempo

openmule nutzt zwei Netze gleichzeitig: **eD2K** mit Servern und **Kad** ohne.

## Server

openmule lädt beim ersten Start eine Serverliste und verbindet sich mit einem davon. Unter
**Netzwerk** kannst du einen anderen wählen, einen über seine Adresse hinzufügen oder eine ganze
Liste über die URL ihrer `server.met`. Auch das Einfügen eines Links `ed2k://|server|…` geht.

Vorsicht bei Listen von unbekannten Seiten: Manche Server spionieren oder bieten Fälschungen an.

## Kad

Kad verbindet sich von selbst und braucht nichts von dir. Findet es keine Kontakte, prüfe
*Kad-Bootstrap-URL (nodes.dat)* unter **Einstellungen → Erweitert**.

## Ports

Standard sind TCP 4662 und UDP 4672. Ändern kannst du sie unter **Einstellungen → Netzwerk und Ports**, oder du wählst *Bei jedem Start neue zufällige Ports*; dafür muss der Router Ports
automatisch öffnen. Ein ↻ markiert Einstellungen, die einen Neustart brauchen.

## Verschleierung

*Meinen Verkehr vor einfachen Filtern verbergen* ist von Anfang an eingeschaltet und funktioniert wie in
eMule und aMule. So bremsen dich manche Anbieter nicht aus; anonym macht es dich nicht. *Nur mit Clients sprechen, die ihren Verkehr verschleiern* lehnt alle anderen ab, du bekommst also weniger Quellen.

## VPN

Trage die IPv4-Adresse des VPN unter *Zu verwendende Netzwerkadresse* ein. Der gesamte eD2K- und
Kad-Verkehr läuft dann darüber. Fällt das VPN aus, stoppt openmule alles, statt deine normale
Verbindung zu nutzen, und macht weiter, wenn die Adresse wieder da ist.

## Proxy

*Proxy* nimmt Adressen mit `socks5://` und `http://` an, bei Bedarf mit `user:password@`. Er gilt nur
für TCP: Kad und anderer UDP-Verkehr gehen direkt hinaus. Für mehr Privatsphäre nimm ein VPN.

## IPv6

Von Anfang an eingeschaltet, außer mit Proxy oder fester Netzwerkadresse. Es hilft vor allem bei
einer Low ID.

- openmule bittet den Router, die Ports auch für IPv6 zu öffnen. Kann er das nicht, erlaube sie in
  seiner IPv6-Firewall.
- Deine IPv6-Adresse bekommen andere erst, wenn feststeht, dass sie funktioniert. Ändern kannst du
  das unter *Meine IPv6-Adresse weitergeben*.
- Die Server und Kad selbst nutzen weiter IPv4.

## Andere Computer zu Hause

Ist *openmule im lokalen Netzwerk finden* auf beiden eingeschaltet, laden zwei Computer mit vollem
Tempo voneinander, ohne deine Internetverbindung, deine Limits oder die Warteschlange zu nutzen. Die
anderen sehen, dass du openmule nutzt, nicht was du freigibst. Es nutzt den UDP-Port 5353.

## Tempo

Unter **Einstellungen → Bandbreite** kannst du eine Vorgabe oder eigene Limits wählen; `0` heißt
kein Limit. Wird das Surfen langsam, während openmule läuft, begrenze den Upload auf etwa 80 % dessen,
was deine Leitung schafft.

Speichere die Limits als Profil, zum Beispiel *Nacht*, und wechsle oben in der Leiste zwischen den
Profilen.

Weiter unten wechselt der **Zeitplan** das Profil von selbst: *Nacht* von 23:00 bis 08:00 oder *Arbeit*
an Werktagen. Sonst gelten deine üblichen Limits, und ein Profil, das du oben in der Leiste wählst,
bleibt, bis der Zeitplan wieder wechselt.
