# Assistentes de IA

O openmule inclui um servidor [MCP](https://modelcontextprotocol.io), então os assistentes compatíveis
podem buscar, baixar e gerenciar suas transferências quando você pedir.

## Conectar um

Crie um token para ele em **Configurações → Acesso remoto**, com as permissões *Usar (baixar, buscar…)*. Depois há duas formas:

**Por HTTP**, se o assistente aceitar: o endereço é `http://<host>:4680/mcp`, com o cabeçalho
`Authorization: Bearer <token>`.

**Como comando**, para assistentes que iniciam seus próprios servidores:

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

O `openmuled` vem no [pacote do serviço](daemon.md). Ele só repassa as mensagens: quem trabalha é o
openmule de `--url`.

## O que ele pode fazer

| Ferramentas | Para |
|---|---|
| `get_status`, `connect`, `use_profile` | estado, servidores e perfil de velocidade |
| `search`, `download`, `add_link`, `import_collection` | encontrar e adicionar arquivos |
| `list_downloads`, `control_download`, `set_priority`, `set_preview`, `set_category` | gerenciar downloads |
| `list_library`, `list_uploads`, `file_comments`, `rate_file` | o que você compartilha, e comentários |
| `import_emule` | importar um perfil do eMule ou do aMule; precisa de todas as permissões |

Depois peça com suas palavras: *“Busque a última imagem do Debian e baixe a que tiver mais fontes.”*
