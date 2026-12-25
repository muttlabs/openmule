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

**Configurações → Geral → Salvar um backup** gera um arquivo ZIP com sua identidade, créditos, servidores,
lista de arquivos compartilhados, estatísticas e configurações. **Restaurar um backup**, neste computador
ou em um novo, coloca tudo no lugar na próxima vez que o openmule iniciar; o que for substituído fica em
uma pasta `replaced-…` junto dos seus dados.

Ele não inclui os downloads: para guardá-los também, feche o openmule e copie a pasta de dados inteira.

Não passe seus backups a ninguém: quem tem sua identidade pode usar seus créditos, e as configurações
contêm seus tokens de acesso. Não use a mesma identidade em dois computadores ao mesmo tempo.

## Desinstalar

Ao desinstalar, a pasta de dados fica no lugar. Apague-a manualmente para remover tudo, depois de tirar
os downloads que quiser guardar.
