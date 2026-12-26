# Schutz

## Leecher

Leecher nehmen, ohne zu geben, oder tricksen, um sich vorzudrängeln. Mit *Vor Leechern schützen* (von Anfang an eingeschaltet):

- werden alle, die ständig ihre Identität wechseln, für zwei Stunden gesperrt
- kommen alle, die immer wieder anfragen, ans Ende der Schlange und werden gesperrt, wenn sie
  weitermachen

Eigene Regeln legst du unter **Einstellungen → Schutz** an. Jede sucht einen Text im Namen oder
in der Software des Clients und sperrt ihn dann, schickt ihm nie etwas oder bedient ihn zuletzt.
Computer in deinem lokalen Netzwerk werden nie bestraft.

## Unerwünschte Nachrichten

*Spam-Nachrichten filtern* verwirft Nachrichten von Fremden, die Weblinks enthalten, und solche,
die in Massen kommen. *Nur Nachrichten von Freunden* verwirft alle anderen.

## Adressen sperren

openmule liest beim Start einen IP-Filter aus der Datei `ipfilter.dat` im
[Datenordner](updates.md), im selben Format wie eMule. Auch IPv6-Zeilen gehen:

```
001.002.003.000 - 001.002.003.255 , 000 , Beschreibung
2001:db8::/32 , 000 , Beschreibung
```

## Gefährliche Dateien

- [Wahrscheinliche Fälschungen](searching.md) werden in den Suchergebnissen ausgeblendet.
- openmule fragt, bevor es ein heruntergeladenes Programm öffnet.
- *Vor dem erneuten Herunterladen einer Datei fragen* warnt dich bei Dateien, die du schon einmal fertiggestellt
  oder abgebrochen hast.

## Was andere sehen

Diese Netze sind öffentlich. Andere sehen deine IP-Adresse, deinen Namen im Netzwerk und die Dateien,
die du freigibst. Die Verschleierung verbirgt den Verkehr nur vor einfachen Filtern. Wenn du ein VPN
nutzt, siehe [wie du openmule daran bindest](network.md).
