# Configuração

Quase tudo pode ser mudado em **Configurações**, que tem um campo de busca. Esta página lista as chaves do
`openmule.toml`, para servidores e contêineres.

- O arquivo fica na [pasta de dados](updates.md). Edite-o com o openmule parado.
- Toda chave com um único valor também pode ser uma variável de ambiente: `OPENMULE_` e a chave em
  maiúsculas, como `OPENMULE_TCP_PORT=5000`. Listas de pastas são separadas por vírgulas. As variáveis
  valem mais que o arquivo.
- `openmuled print-config` mostra todas as configurações em uso.

## Geral

| Chave | Padrão | O que é |
|---|---|---|
| `nick` | `openmule user` | seu nome na rede |
| `auto_connect` | `true` | conectar ao iniciar |
| `check_updates` | `true` | procurar uma versão nova uma vez por dia |
| `keep_awake` | `false` | manter o computador acordado durante as transferências (app de desktop) |
| `countries` | `true` | mostrar o país de cada usuário; baixa a lista gratuita da [DB-IP](https://db-ip.com) (CC BY 4.0) uma vez por mês |

## Pastas e compartilhamento

| Chave | Padrão | O que é |
|---|---|---|
| `data_dir` | [depende do sistema](updates.md) | configurações, identidade e listas |
| `incoming_dir`, `temp_dir` | `Incoming` e `Temp` na pasta de dados | downloads concluídos e incompletos |
| `shared_dirs` | | outras pastas para compartilhar |
| `powershare_auto` | `true` | servir primeiro os arquivos raros |
| `chunk_selection` | `rarest` | quais partes baixar primeiro: `rarest`, `spread` ou `sequential` |

## Velocidade

| Chave | Padrão | O que é |
|---|---|---|
| `max_download_kbps`, `max_upload_kbps` | `0` | limites em KB/s; `0` é nenhum |
| `speed_sense` | `false` | enviar mais devagar quando a conexão fica lenta, como o Upload SpeedSense do eMule; envia pings a servidores STUN da Cloudflare e do Google |
| `upload_slots` | `4` | para quantas pessoas você envia ao mesmo tempo |
| `max_connections` | `200` | conexões abertas |

## Rede

| Chave | Padrão | O que é |
|---|---|---|
| `tcp_port`, `udp_port` | `4662`, `4672` | portas |
| `random_ports` | `false` | portas novas a cada início |
| `upnp` | `true` | abrir as portas no roteador |
| `stun` | `true` | obter uma porta pública atrás do endereço compartilhado do provedor (CGNAT), com um servidor STUN |
| `kad` | `true` | usar a Kad |
| `obfuscation` | `true` | esconder o tráfego de filtros simples |
| `require_obfuscation` | `false` | recusar clientes que não fazem isso |
| `nat_traversal` | `true` | conectar usuários com Low ID entre si |
| `ipv6` | `true` | usar IPv6 |
| `ipv6_advertise` | `verified` | dar seu IPv6 aos outros: `verified`, `always` ou `never` |
| `lan_discovery` | `false` | encontrar o openmule na rede local |
| `bind_address` | | endereço IPv4 usado por todo o tráfego, como o de uma VPN |
| `proxy` | | `socks5://[user:password@]host:port` ou `http://…` |
| `server_met_url`, `nodes_dat_url` | | de onde vêm a lista de servidores e os contatos da Kad |

## Proteção

| Chave | Padrão | O que é |
|---|---|---|
| `protection` | `true` | proteção contra leechers |
| `message_filter` | `true` | filtro de spam das mensagens |
| `friends_only_messages` | `false` | aceitar só mensagens de amigos |
| `show_shares` | `nobody` | quem pode ver a lista dos seus arquivos compartilhados: `nobody` (ninguém), `friends` (amigos) ou `everybody` (todos) |
| `download_validator` | `true` | perguntar antes de baixar um arquivo de novo |

## Acesso remoto

| Chave | Padrão | O que é |
|---|---|---|
| `api_bind` | `127.0.0.1:4680` | onde a interface web e a API escutam |
| `api_token` | | token principal; um é criado se outros aparelhos puderem se conectar |
| `web_dir` | `ui/dist` | pasta da interface web |

## Listas

Ficam no fim do arquivo, e cada uma pode se repetir:

```toml
[[categories]]
name = "Filmes"
incoming_dir = "/data/films"

[[profiles]]
name = "Noite"
max_upload_kbps = 0
max_download_kbps = 0
upload_slots = 8
max_connections = 400

[[schedule]]
profile = "Night"
from = "23:00"
to = "08:00"
days = [1, 2, 3, 4, 5]  # 1 = segunda … 7 = domingo; sem esta linha, todos os dias

[[leecher_rules]]
field = "software"    # ou "nick"
pattern = "badmod"
action = "no_upload"  # ban, no_upload ou low_score

[[api_tokens]]
name = "Grafana"
token = "um texto longo e aleatório"
scope = "read"        # read, control ou admin
```

As [buscas salvas](searching.md) e as [mensagens](notifications.md) têm suas próprias seções.
