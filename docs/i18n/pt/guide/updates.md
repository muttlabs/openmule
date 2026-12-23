# Atualizações e seus dados

## Atualizar

O openmule procura uma versão nova uma vez por dia e avisa na barra de baixo. Nada é instalado sem
você.

- **Aplicativo para computador**: clique no aviso. O openmule baixa a versão nova, confere a
  assinatura, instala e reinicia. Seus downloads continuam.
- **Serviço**: troque os arquivos pelos do pacote novo e reinicie-o.
- **Docker**: baixe a imagem nova e recrie o contêiner. Veja [Docker](docker.md).

**Configurações → Geral** mostra a versão que você tem. As versões de teste (`-rc`) só são
oferecidas se você já usa uma. Para não verificar mais, desative *Avisar quando sair uma nova versão*.

## Onde estão seus dados

| Sistema | Pasta |
|---|---|
| Windows | `%APPDATA%\openmule` |
| macOS | `~/Library/Application Support/openmule` |
| Linux | `~/.config/openmule`, ou `$XDG_CONFIG_HOME/openmule` |
| Docker | `/config` |

Ela guarda suas configurações (`openmule.toml`), identidade, créditos, lista de servidores e lista de
arquivos compartilhados. As pastas `Temp` e `Incoming`, com seus downloads, também ficam lá se você não
as moveu.

## Cópias de segurança

Feche o openmule e copie a pasta inteira. O que não pode ser refeito é `userhash.dat` e `cryptkey.dat`
(sua identidade) e `clients.met` (os créditos que outros ganharam com você). Não os passe a ninguém:
quem tem sua identidade pode usar seus créditos.

## Desinstalar

Ao desinstalar, a pasta de dados fica no lugar. Apague-a manualmente para remover tudo, depois de tirar
os downloads que quiser guardar.
