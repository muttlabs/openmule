# KI-Assistenten

openmule enthält einen [MCP](https://modelcontextprotocol.io)-Server. Assistenten, die das
unterstützen, können auf deinen Wunsch suchen, laden und deine Übertragungen verwalten.

## Einen verbinden

Erstelle ihm unter **Einstellungen → Fernzugriff** ein Token mit den Rechten *Nutzen (herunterladen, suchen…)*. Dann gibt es zwei Wege:

**Über HTTP**, wenn der Assistent es kann: Die Adresse ist `http://<host>:4680/mcp`, mit dem Header
`Authorization: Bearer <token>`.

**Als Befehl**, für Assistenten, die ihre Server selbst starten:

```json
{
  "mcpServers": {
    "openmule": {
      "command": "openmuled",
      "args": ["mcp", "--url", "http://nas.local:4680", "--token", "<token>"]
    }
  }
}
```

`openmuled` steckt im [Archiv des Dienstes](daemon.md). Es reicht nur Nachrichten weiter: Die Arbeit
macht das openmule unter `--url`.

## Was er kann

| Werkzeuge | Wofür |
|---|---|
| `get_status`, `connect`, `use_profile` | Status, Server und Tempoprofil |
| `search`, `download`, `add_link`, `import_collection` | Dateien finden und hinzufügen |
| `list_downloads`, `control_download`, `set_priority`, `set_preview`, `set_category` | Downloads verwalten |
| `list_library`, `list_uploads`, `file_comments`, `rate_file` | was du freigibst, und Kommentare |
| `import_emule` | ein Profil von eMule oder aMule importieren; braucht alle Rechte |

Frag dann in deinen eigenen Worten: *„Such das neueste Debian-Image und lade das mit den meisten
Quellen.“*
