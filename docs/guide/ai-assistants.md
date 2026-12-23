# AI assistants

openmule includes an [MCP](https://modelcontextprotocol.io) server, so assistants that support it
can search, download and manage your transfers when you ask them to.

## Connect one

Create a token for it under **Settings → Remote access**, with the rights *Use (download, search…)*. Then there are two ways:

**Over HTTP**, if the assistant supports it: the address is `http://<host>:4680/mcp`, with the
header `Authorization: Bearer <token>`.

**As a command**, for assistants that start their servers themselves:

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

`openmuled` comes in the [daemon's archive](daemon.md). It only passes messages on: the openmule
at `--url` does the work.

## What it can do

| Tools | For |
|---|---|
| `get_status`, `connect`, `use_profile` | state, servers and speed profile |
| `search`, `download`, `add_link`, `import_collection` | finding and adding files |
| `list_downloads`, `control_download`, `set_priority`, `set_preview`, `set_category` | managing downloads |
| `list_library`, `list_uploads`, `file_comments`, `rate_file` | what you share, and comments |
| `import_emule` | importing an eMule or aMule profile; needs full rights |

Then ask in your own words: *“Search for the latest Debian image and download the one with the most
sources.”*
