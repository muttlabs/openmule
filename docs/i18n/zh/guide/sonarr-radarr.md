# Sonarr 和 Radarr

[Sonarr](https://sonarr.tv) 和 [Radarr](https://radarr.video) 可以通过 openmule 搜索 eD2K 和 Kad，并导入它下载的内容。对它们来说，openmule 就像一个 Torznab 索引器和一个 aria2 下载客户端。

## 设置

先在 **设置 → 远程访问** 中创建一个令牌，权限选 *使用（下载、搜索…）*。然后在每个程序中：

1. **Settings → Download Clients → + → Aria2**

   | 字段 | 值 |
   |---|---|
   | Host、Port | openmule 所在的地址，`4680` |
   | XML RPC Path | Sonarr 用 `/rpc/sonarr`，Radarr 用 `/rpc/radarr` |
   | Secret Token | 令牌 |

2. **Settings → Indexers → + → Torznab**

   | 字段 | 值 |
   |---|---|
   | URL | `http://<openmule>:4680/torznab` |
   | API Path | `/api` |
   | API Key | 令牌 |
   | Download Client（高级设置） | 第 1 步中的那个 |

如果你还使用 torrent 客户端，**不要把 *Download Client* 留空**。对 Sonarr 和 Radarr 来说，openmule 的结果就是 torrent：它们可能会把结果发给那个客户端，而在那里永远不会开始下载。其他索引器也请选择 torrent 客户端，因为 openmule 不接受 torrent。

## 文件夹

这些程序会在 openmule 给出的路径中查找完成的文件。使用 Docker 时，请在所有容器中把 openmule 的完成下载文件夹挂载到相同的路径，或添加 *Remote Path Mapping*。

如果该文件夹和媒体库在同一个磁盘上，并且程序在同一个挂载文件夹中能看到两者，导入就不占用额外空间（使用硬链接）。否则会多出一份副本。

## 使用须知

- eD2K 的队列很慢。最好与其他来源配合使用，适合老的或稀有的作品。
- 剧集或电影的每个标题最多需要搜索 40 秒。
- 像 `Temporada 1 Capitulo 2` 这样的名称，如果明确就是所请求的剧集，会变成 `Title S01E02 …`。名称中没有年份的电影会列出，但程序不会采用。
- 下载会放入以程序命名的分类，该分类可以有自己的文件夹。导入后仍会继续共享。
- 三天没有收到任何数据的下载会被放弃，程序会寻找另一个。如果它什么都没下载到，openmule 会取消它，否则会暂停它。
- eD2K 没有新文件列表。取而代之的是你[保存的搜索](searching.md)的结果。

## 如果遇到问题

- **交互式搜索中没有 openmule。** 只添加下载客户端是不够的：还要添加索引器（第 2 步），并启用 *Enable Interactive Search*。
- **索引器已添加，但找不到任何结果。** 请确认 openmule 已连接，并在 openmule 中搜索相同的标题。这些程序使用它们所知道的标题，通常是英文标题。名称不能明确看出是哪一集的文件会被排除，疑似虚假的文件也一样。
- **openmule 中没有这个下载。** 请查看 **全部**：**活动** 只显示此刻正在接收数据的下载。如果那里也没有，它很可能被发给了你的 torrent 客户端：请在索引器中设置 *Download Client*，从另一个客户端中删除该下载，然后重新请求。
- **在 openmule 中开始的下载没有出现在 *Activity* 中。** 这些程序只能看到它们自己请求的下载。完成后，请使用它们的 *Manual Import*。
- **下载完成但没有导入。** 程序在该路径下看不到文件：请参阅[文件夹](#文件夹)。
