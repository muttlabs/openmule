# Asistentes de IA

openmule incluye un servidor [MCP](https://modelcontextprotocol.io), así que los asistentes que lo
admiten pueden buscar, descargar y gestionar tus transferencias cuando se lo pidas.

## Conectar uno

Crea un token para él en **Ajustes → Acceso remoto**, con los permisos *Usar (descargar, buscar…)*. Después hay dos formas:

**Por HTTP**, si el asistente lo admite: la dirección es `http://<host>:4680/mcp`, con la cabecera
`Authorization: Bearer <token>`.

**Como programa**, para los asistentes que arrancan ellos mismos sus servidores:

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

`openmuled` viene en el [archivo del servicio](daemon.md). Solo pasa los mensajes: el trabajo lo
hace el openmule de `--url`.

## Qué puede hacer

| Herramientas | Para |
|---|---|
| `get_status`, `connect`, `use_profile` | estado, servidores y perfil de velocidad |
| `search`, `download`, `add_link`, `import_collection` | buscar y añadir archivos |
| `list_downloads`, `control_download`, `set_priority`, `set_preview`, `set_category` | gestionar descargas |
| `list_library`, `list_uploads`, `file_comments`, `rate_file` | lo que compartes, y comentarios |
| `import_emule` | importar un perfil de eMule o aMule; necesita todos los permisos |

Luego pídelo con tus palabras: *«Busca la última imagen de Debian y descarga la que tenga más
fuentes».*
