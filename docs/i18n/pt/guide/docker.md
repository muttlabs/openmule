# Docker

A imagem é `muttlabs/openmule` no Docker Hub e `ghcr.io/muttlabs/openmule` no GitHub, para amd64,
arm64 e armv7. Tags: `latest`, `X.Y` e `X.Y.Z` para as versões normais, `X.Y.Z-rc.N` para as de
teste.

## Iniciar

```sh
mkdir -p config incoming temp
docker run -d --name openmule --restart unless-stopped --user "$(id -u):$(id -g)" \
  -p 4662:4662/tcp -p 4672:4672/udp -p 4680:4680/tcp \
  -v "$PWD/config:/config" -v "$PWD/incoming:/data/incoming" -v "$PWD/temp:/data/temp" \
  muttlabs/openmule:latest
docker logs openmule   # mostra o token de acesso criado na primeira vez
```

Abra `http://<host>:4680` e digite o token.

[docker/compose.yaml](../../../../docker/compose.yaml) é um exemplo completo para o Docker Compose.

## Pastas

| No contêiner | O que é |
|---|---|
| `/config` | configurações, identidade, créditos, lista de servidores |
| `/data/temp` | downloads incompletos |
| `/data/incoming` | downloads concluídos, que são compartilhados |

- Para compartilhar mais pastas, monte-as e liste-as em `OPENMULE_SHARED_DIRS`, separadas por
  vírgulas.
- `--user` decide de quem são os arquivos. Use o usuário e o grupo donos das pastas na máquina, ou o
  openmule não conseguirá gravar nelas.
- Qualquer configuração pode ser dada como variável: veja [Configuração](configuration.md).
- O horário de velocidade segue o relógio do contêiner. Defina seu fuso com
  `-e TZ=America/Sao_Paulo`.

## High ID

`-p` abre as portas na máquina que roda o Docker, não no seu roteador. Redirecione **TCP 4662** e
**UDP 4672** no roteador para essa máquina.

O openmule não consegue abri-las sozinho a partir da rede padrão do Docker. No Linux consegue, se o
contêiner usar a rede da própria máquina: `--network host` no lugar das opções `-p`, ou
`network_mode: host` no Compose sem `ports:`. As portas 4662, 4672 e 4680 precisam então estar livres
na máquina.

## Por um contêiner de VPN

Dê ao openmule a rede do contêiner da VPN com `network_mode: "service:vpn"` e passe as `ports:` dele
para o serviço da VPN. Para um High ID, a VPN precisa redirecionar as portas.

## Atualizar

```sh
docker pull muttlabs/openmule:latest
docker rm -f openmule   # depois, o mesmo docker run de antes
```

Com o Compose: `docker compose pull && docker compose up -d`. Seus dados continuam nas pastas
montadas.
