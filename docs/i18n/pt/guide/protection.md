# Proteção

## Leechers

Leechers pegam sem dar nada, ou trapaceiam para furar a fila. Com *Proteger-me de leechers* ativado
(vem assim), o openmule:

- bloqueia por duas horas quem fica mudando de identidade
- manda para o fim da fila quem pede sem parar, e bloqueia quem continua

Você pode adicionar suas regras em **Configurações → Proteção**. Cada uma procura um texto no nome ou
no software do cliente e então o bloqueia, nunca envia nada a ele ou o atende por último. Os computadores
da sua rede local nunca são punidos.

## Mensagens indesejadas

*Filtrar mensagens de spam* descarta mensagens de desconhecidos que contêm links da web e as que
chegam em enxurrada. *Só mensagens de amigos* descarta todas as outras.

## Bloquear endereços

Ao iniciar, o openmule lê um filtro de IP do arquivo `ipfilter.dat` na [pasta de dados](updates.md), no
mesmo formato do eMule. Linhas IPv6 também valem:

```
001.002.003.000 - 001.002.003.255 , 000 , descrição
2001:db8::/32 , 000 , descrição
```

## Arquivos perigosos

- Os [prováveis falsos](searching.md) ficam ocultos nos resultados de busca.
- O openmule pergunta antes de abrir um programa que você baixou.
- *Perguntar antes de baixar um arquivo de novo* avisa sobre os arquivos que você já concluiu ou cancelou.

## O que os outros veem

Essas redes são públicas. Os outros veem seu endereço IP, seu nome na rede e os arquivos que você
compartilha. A ofuscação só esconde o tráfego de filtros simples. Se você usa uma VPN, veja
[como prender o openmule a ela](network.md).
