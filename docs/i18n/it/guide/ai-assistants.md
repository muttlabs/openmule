# Assistenti IA

openmule include un server [MCP](https://modelcontextprotocol.io), quindi gli assistenti che lo
supportano possono cercare, scaricare e gestire i tuoi trasferimenti quando glielo chiedi.

## Collegarne uno

Crea un token per lui in **Impostazioni → Accesso remoto**, con i permessi *Uso (scaricare, cercare…)*. Poi ci sono due modi:

**Via HTTP**, se l’assistente lo supporta: l’indirizzo è `http://<host>:4680/mcp`, con l’intestazione
`Authorization: Bearer <token>`.

**Come comando**, per gli assistenti che avviano da soli i loro server:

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

`openmuled` si trova nell’[archivio del servizio](daemon.md). Passa solo i messaggi: il lavoro lo fa
l’openmule di `--url`.

## Cosa può fare

| Strumenti | Per |
|---|---|
| `get_status`, `connect`, `use_profile` | stato, server e profilo di velocità |
| `search`, `download`, `add_link`, `import_collection` | trovare e aggiungere file |
| `list_downloads`, `control_download`, `set_priority`, `set_preview`, `set_category` | gestire i download |
| `list_library`, `list_uploads`, `file_comments`, `rate_file` | cosa condividi, e commenti |
| `import_emule` | importare un profilo di eMule o aMule; richiede tutti i permessi |

Poi chiedi con parole tue: *«Cerca l’ultima immagine di Debian e scarica quella con più fonti».*
