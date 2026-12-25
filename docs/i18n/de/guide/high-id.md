# Eine High ID bekommen

Andere können sich nur mit dir verbinden, wenn deine Ports offen sind. Bei eD2K heißt das **High
ID**; bei Kad ist man dann **offen** statt hinter einer Firewall. Mit einer Low ID lädst du auch,
aber von weniger Quellen und langsamer.

Die Leiste unten und die Seite **Netzwerk** zeigen, welche du hast.

## Was du tun kannst

1. **Lass openmule die Ports öffnen.** *Ports am Router automatisch öffnen* ist unter
   **Einstellungen → Netzwerk und Ports** von Anfang an eingeschaltet. Die meisten Heimrouter können
   das (UPnP, PCP oder NAT-PMP), bei manchen musst du UPnP erst einschalten.
2. **Oder öffne sie selbst.** Leite in der Portweiterleitung deines Routers **TCP 4662** und
   **UDP 4672** an den Computer weiter, auf dem openmule läuft. **Netzwerk** zeigt die verwendeten
   Ports, falls du sie geändert hast.
3. **Erlaube openmule in der Firewall** des Computers.
4. **Verbinde dich neu** mit dem Server: Er bestimmt deine ID beim Verbinden.

Bei Docker beachte die Hinweise auf [dessen Seite](docker.md).

Die Seite **Netzwerk** prüft deine Verbindung und sagt, was zu tun ist; **Erneut prüfen** wiederholt die
Tests. Kein fremder Dienst ist nötig: Der Server und andere Kad-Nutzer versuchen, deine Ports zu
erreichen.

## Wenn es nicht geht

Manche Anbieter stecken viele Kunden hinter eine Adresse (CGNAT); dann hilft keine Einstellung am
Router. Du kannst deinen Anbieter um eine öffentliche IPv4-Adresse bitten oder ein VPN nutzen, das
Ports weiterleitet. Davon abgesehen:

- **IPv6** klappt oft, wenn IPv4 nicht geht. Es ist von Anfang an eingeschaltet; siehe
  [Netzwerke, VPN und Tempo](network.md).
- **Low IDs miteinander verbinden** lässt zwei Nutzer mit Low ID mit Hilfe eines Servers oder von
  Kad zueinander finden. Dafür muss Kad eingeschaltet sein; es klappt mit den meisten Heimroutern und
  mit neueren Versionen anderer Clients.
