# Fernzugriff

Der Dienst und das Docker-Image bieten auf Port 4680 eine Weboberfläche, die auf Computern, Tablets
und Handys funktioniert. Mit Docker ist sie sofort bereit. Der Dienst antwortet nur auf seinem
eigenen Gerät, bis du es änderst.

## Für andere Geräte öffnen

1. Setze die Adresse auf `0.0.0.0:4680`: unter **Einstellungen → Fernzugriff**, mit
   `api_bind = "0.0.0.0:4680"` in `openmule.toml` oder mit `OPENMULE_API_BIND`.
2. Starte openmule neu. Es erzeugt ein Zugriffstoken und schreibt es ins Protokoll und in
   `openmule.toml` (`api_token`). Du kannst auch ein eigenes setzen.
3. Öffne `http://<host>:4680` auf dem anderen Gerät und gib das Token ein.

## Aus der Desktop-App

Die Desktop-App kann ein anderes openmule steuern: **Einstellungen → Verbindungen → Anderes openmule…**. Merke es dir unter einem Namen, zum Beispiel *NAS*, um hin und her zu wechseln.

## Zugriffstokens

Das Haupttoken darf alles. Unter **Einstellungen → Fernzugriff → Zugriffstokens** kannst du
weitere für jede Person, App oder Übersicht anlegen und einzeln widerrufen:

| Rechte | Darf |
|---|---|
| Nur ansehen | Listen und Status sehen, aber keine Dateien öffnen |
| Nutzen (herunterladen, suchen…) | auch suchen, laden, anhalten, verbinden und Dateien abspielen |
| Alles | auch Einstellungen und Tokens ändern und Dateien umbenennen, verschieben oder löschen |

Ein Token wird nur einmal gezeigt, beim Erstellen.

## Von unterwegs

Die Weboberfläche nutzt unverschlüsseltes HTTP, öffne Port 4680 also nicht zum Internet. Nimm ein VPN
in dein Heimnetz (WireGuard, Tailscale…) oder einen Reverse Proxy mit HTTPS. Mit
[Caddy](https://caddyserver.com) sind es drei Zeilen:

```
openmule.example.com {
    reverse_proxy 127.0.0.1:4680
}
```

Setze mit einem Proxy immer ein Zugriffstoken: Seine Anfragen kommen vom selben Gerät.
