# Assistants IA

openmule contient un serveur [MCP](https://modelcontextprotocol.io) : les assistants compatibles
peuvent chercher, télécharger et gérer vos transferts quand vous le leur demandez.

## En connecter un

Créez-lui un jeton dans **Réglages → Accès à distance**, avec les droits *Utilisation (télécharger, rechercher…)*. Il y a ensuite deux façons :

**En HTTP**, si l’assistant le permet : l’adresse est `http://<host>:4680/mcp`, avec l’en-tête
`Authorization: Bearer <token>`.

**Comme commande**, pour les assistants qui lancent eux-mêmes leurs serveurs :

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

`openmuled` se trouve dans [l’archive du service](daemon.md). Il ne fait que passer les messages :
c’est l’openmule de `--url` qui travaille.

## Ce qu’il peut faire

| Outils | Pour |
|---|---|
| `get_status`, `connect`, `use_profile` | état, serveurs et profil de vitesse |
| `search`, `download`, `add_link`, `import_collection` | chercher et ajouter des fichiers |
| `list_downloads`, `control_download`, `set_priority`, `set_preview`, `set_category` | gérer les téléchargements |
| `list_library`, `list_uploads`, `file_comments`, `rate_file` | ce que vous partagez, et les commentaires |
| `import_emule` | importer un profil eMule ou aMule ; demande tous les droits |

Puis demandez avec vos mots : *« Cherche la dernière image de Debian et télécharge celle qui a le
plus de sources. »*
