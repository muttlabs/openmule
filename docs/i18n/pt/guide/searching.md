# Buscar

Digite algumas palavras na caixa de cima de qualquer página, ou em **Buscar**, e pressione Enter. O
openmule pergunta aos servidores eD2K e à Kad ao mesmo tempo, e os resultados aparecem conforme eles
respondem.

- Mais fontes significam um download mais rápido.
- *Mais resultados* procura mais longe.
- Poucos resultados ou nenhum? Use menos palavras, ou outras: a busca é feita nos nomes dos arquivos.

## Filtros

Você pode escolher o tipo de arquivo, o tamanho mínimo e máximo, a extensão, o mínimo de fontes e a
rede. *Só com fontes completas* e *Ocultar arquivos que já tenho* reduzem a lista que você já tem.

## Abas

Cada busca abre na sua aba. Se você repetir a mesma, a aba dela é atualizada. Feche uma com o **×**, um
clique do meio ou a tecla Delete. Passando de doze, as mais antigas se fecham sozinhas. Todas as
janelas conectadas ao mesmo openmule mostram as mesmas abas.

## Prováveis falsos

O openmule marca os resultados suspeitos e oculta os que parecem falsos:

- programas que fingem ser um vídeo, uma música ou um documento
- arquivos pequenos demais para o que dizem ser
- o mesmo arquivo compartilhado com nomes que não têm nada a ver
- arquivos que outros usuários avaliaram como falsos

Desmarque *Ocultar prováveis falsos* para vê-los. Nada detecta todos os falsos: leia os comentários nos
detalhes do download e tenha cuidado com programas.

## Buscas salvas

*Guardar pesquisa* guarda uma busca e a repete a cada 6 horas. O openmule avisa quando aparecem arquivos
que ainda não tinha mostrado, também no [celular](notifications.md) se você quiser.

No `openmule.toml` você pode escolher de quanto em quanto tempo, de 1 a 168 horas:

```toml
[[saved_searches]]
text = "debian netinst"
type = "Iso"          # opcional: Audio, Video, Image, Doc, Pro, Arc, Iso
min_size = 100000000  # opcional, em bytes
every_hours = 12
```
