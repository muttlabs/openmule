# AI 助手

openmule 内置 [MCP](https://modelcontextprotocol.io) 服务器，支持它的助手可以按你的要求搜索、下载和管理传输。

## 连接助手

在 **设置 → 远程访问** 中为它创建一个令牌，权限选 *使用（下载、搜索…）*。然后有两种方式：

**通过 HTTP**，如果助手支持：地址为 `http://<host>:4680/mcp`，并带上请求头 `Authorization: Bearer <token>`。

**作为命令**，适合自己启动服务器的助手：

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

`openmuled` 在[服务的压缩包](daemon.md)中。它只负责传递消息：实际工作由 `--url` 指向的 openmule 完成。

## 它能做什么

| 工具 | 用途 |
|---|---|
| `get_status`、`connect`、`use_profile` | 状态、服务器和速度配置 |
| `search`、`download`、`add_link`、`import_collection` | 查找和添加文件 |
| `list_downloads`、`control_download`、`set_priority`、`set_preview`、`set_category` | 管理下载 |
| `list_library`、`list_uploads`、`file_comments`、`rate_file` | 你共享的内容和评论 |
| `import_emule` | 导入 eMule 或 aMule 的配置；需要全部权限 |

然后用自己的话提出要求：“搜索最新的 Debian 镜像，下载来源最多的那个。”
