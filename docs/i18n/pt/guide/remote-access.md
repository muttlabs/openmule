# Acesso remoto

O serviço e a imagem do Docker oferecem uma interface web na porta 4680 que funciona em computadores,
tablets e celulares. Com o Docker ela já está pronta. O serviço só responde na própria máquina até você
dizer o contrário.

## Abrir para outros aparelhos

1. Defina o endereço `0.0.0.0:4680`: em **Configurações → Acesso remoto**, com
   `api_bind = "0.0.0.0:4680"` no `openmule.toml` ou com `OPENMULE_API_BIND`.
2. Reinicie o openmule. Ele cria um token de acesso e o escreve no registro e no `openmule.toml`
   (`api_token`). Você também pode definir o seu.
3. Abra `http://<host>:4680` no outro aparelho e digite o token.

## Pelo aplicativo para computador

O aplicativo pode controlar outro openmule: **Configurações → Conexões → Outro openmule…**.
Guarde-o com um nome, por exemplo *NAS*, para ir e voltar.

## Tokens de acesso

O token principal pode tudo. Em **Configurações → Acesso remoto → Tokens de acesso** você pode criar
outros para cada pessoa, aplicativo ou painel, e revogá-los um a um:

| Permissões | Pode |
|---|---|
| Só ver | ver listas e estado, mas não abrir arquivos |
| Usar (baixar, buscar…) | também buscar, baixar, pausar, conectar e reproduzir arquivos |
| Tudo | também mudar configurações e tokens, e renomear, mover ou excluir arquivos |

Um token só é mostrado uma vez, quando você o cria.

## Fora de casa

A interface web usa HTTP sem criptografia, então não abra a porta 4680 para a internet. Use uma VPN para a
sua rede (WireGuard, Tailscale…) ou um proxy reverso com HTTPS. Com o
[Caddy](https://caddyserver.com) são três linhas:

```
openmule.example.com {
    reverse_proxy 127.0.0.1:4680
}
```

Com um proxy, defina sempre um token de acesso: os pedidos dele vêm da mesma máquina.
