# Sonarr e Radarr

O [Sonarr](https://sonarr.tv) e o [Radarr](https://radarr.video) podem buscar no eD2K e na Kad pelo
openmule e importar o que ele baixa. Para eles, o openmule parece um indexador Torznab e um cliente de
download aria2.

## Configurar

Primeiro crie um token em **Configurações → Acesso remoto**, com as permissões *Usar (baixar, buscar…)*. Depois, em cada programa:

1. **Settings → Download Clients → + → Aria2**

   | Campo | Valor |
   |---|---|
   | Host, Port | onde está o openmule, `4680` |
   | XML RPC Path | `/rpc/sonarr` no Sonarr, `/rpc/radarr` no Radarr |
   | Secret Token | o token |

2. **Settings → Indexers → + → Torznab**

   | Campo | Valor |
   |---|---|
   | URL | `http://<openmule>:4680/torznab` |
   | API Path | `/api` |
   | API Key | o token |
   | Download Client (configurações avançadas) | o do passo 1 |

**Não deixe *Download Client* vazio** se você também usa um cliente de torrent. Para o Sonarr e o Radarr,
os resultados do openmule são torrents: eles podem mandá-los para esse cliente, onde nunca começam.
Escolha também o cliente de torrent nos seus outros indexadores, porque o openmule recusa torrents.

## Pastas

Os programas procuram os arquivos concluídos no caminho que o openmule informa. Com o Docker, monte a
pasta de downloads concluídos do openmule no mesmo caminho em todos os contêineres, ou adicione um
*Remote Path Mapping*.

Se essa pasta e a biblioteca estão no mesmo disco, e o programa vê as duas dentro de uma única pasta
montada, a importação não ocupa mais espaço (é um hard link). Caso contrário, é uma segunda cópia.

## O que esperar

- As filas do eD2K são lentas. Funciona melhor ao lado de outras fontes, e para títulos antigos ou raros.
- Uma busca leva até 40 segundos para cada título que a série ou o filme tem.
- Nomes como `Temporada 1 Capitulo 2` viram `Title S01E02 …` quando são claramente o episódio pedido.
  Filmes sem ano no nome aparecem na lista, mas os programas não os aceitam.
- Os downloads vão para uma categoria com o nome do programa, que pode ter sua própria pasta. Continuam
  compartilhados depois da importação.
- Um download que não recebe nada por três dias é abandonado, e o programa procura outro. O openmule o
  cancela se ele não tinha nada, e senão o pausa.
- O eD2K não tem uma lista de arquivos novos. No lugar dela entram os resultados das suas
  [buscas salvas](searching.md).

## Se algo não funcionar

- **O openmule não aparece na busca interativa.** Só o cliente de download não basta: adicione também o
  indexador (passo 2), com *Enable Interactive Search* ativado.
- **O indexador está lá, mas não encontra nada.** Veja se o openmule está conectado e busque o mesmo título
  no openmule. Os programas usam o título que conhecem, muitas vezes o inglês. Arquivos cujo nome não deixa
  claro qual é o episódio ficam de fora, assim como os prováveis falsos.
- **O download não está no openmule.** Olhe em **Todos**: **Ativos** só mostra o que está recebendo dados
  naquele momento. Se não estiver lá, provavelmente foi para o seu cliente de torrent: escolha o *Download
  Client* no indexador, remova o download do outro cliente e peça de novo.
- **Um download iniciado no openmule não está em *Activity*.** Os programas só veem o que eles mesmos
  pediram. Quando terminar, use o *Manual Import* deles.
- **Termina, mas não é importado.** O programa não vê o arquivo nesse caminho: veja [Pastas](#pastas).
