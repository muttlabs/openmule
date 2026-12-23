# Solução de problemas

A página **Rede** diz o que está errado e como resolver, e mostra o registro.

## Estou com Low ID

Veja [Conseguir um High ID](high-id.md). Se você acabou de abrir as portas, desconecte-se do servidor e
conecte-se de novo.

## Os downloads não começam

- *Na fila* é normal: cada fonte atende poucas pessoas por vez.
- Sem fontes, talvez o arquivo seja raro demais. Deixe-o ali: elas podem aparecer em alguns dias.
- Confira se você está conectado a um servidor e à Kad.

## Está lento

- Consiga um High ID e compartilhe mais.
- Não limite demais o envio: seus créditos dependem dele.
- Vários downloads ao mesmo tempo aproveitam melhor sua conexão do que um só.

## Não conecta a nenhum servidor

Servidores vêm e vão. Tente outro em **Rede**, ou baixe a lista de novo adicionando a URL dela. A
Kad funciona sem servidores.

## A interface web não abre

- Por padrão, o serviço só responde na própria máquina. Veja
  [Acesso remoto](remote-access.md).
- Confira se nada mais usa a porta 4680.

## Perdi o token de acesso

É o `api_token` no `openmule.toml`, na [pasta de dados](updates.md). Você pode mudá-lo ali e reiniciar.

## O Docker não consegue gravar arquivos

O usuário do contêiner precisa ser o dono das pastas montadas. Veja [Docker](docker.md).

## Um vídeo não toca no navegador

Instale o `ffmpeg` na máquina que roda o openmule. Veja
[Reproduzir e pré-visualizar](playing.md).

## Diz que há outra instância rodando

Dois openmules no mesmo computador não podem usar as mesmas portas nem a mesma pasta de dados. Se o
aplicativo encontrar um já rodando, conecta-se a ele.

## Relatar um problema

Veja as [issues abertas](https://github.com/muttlabs/openmule/issues) e abra uma se a sua não estiver lá.
Diga o seu sistema, a versão (**Configurações → Geral**) e o que o registro diz. Tire do registro o que
não quiser publicar, como endereços IP. Problemas de segurança vão pela
[política de segurança](../../../../SECURITY.md).
