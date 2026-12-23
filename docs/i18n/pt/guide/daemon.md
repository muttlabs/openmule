# Servidor ou NAS

O `openmuled` é o openmule sem janela, para servidores, NAS e outras máquinas sempre ligadas. Você o
usa pelo navegador. Se prefere contêineres, veja [Docker](docker.md).

## Iniciar

Baixe o arquivo `openmuled` do seu sistema (Linux, Windows ou macOS) na página de
[versões](https://github.com/muttlabs/openmule/releases), descompacte e execute:

```sh
./openmuled                                       # a pasta de dados padrão
./openmuled --data-dir /srv/openmule              # outra
./openmuled --config /etc/openmule/openmule.toml  # outro arquivo de configurações
```

Abra <http://127.0.0.1:4680> na mesma máquina. Para abrir de outros aparelhos, veja
[Acesso remoto](remote-access.md).

## Iniciar com o sistema

No Linux com systemd, salve isto como `/etc/systemd/system/openmule.service`, com o seu usuário e os
seus caminhos. Mantenha juntos os arquivos que vieram no pacote: a pasta `ui` é a interface web.

```ini
[Unit]
Description=openmule
After=network-online.target
Wants=network-online.target

[Service]
User=openmule
WorkingDirectory=/opt/openmule
ExecStart=/opt/openmule/openmuled --data-dir /srv/openmule
Restart=on-failure

[Install]
WantedBy=multi-user.target
```

Depois execute `sudo systemctl enable --now openmule`.

## Outros comandos

```sh
openmuled print-config             # as configurações em uso, em TOML
openmuled health                   # código de saída 0 se o serviço responde
openmuled mcp --url URL --token T  # para assistentes de IA
openmuled --version
```

## Registro

O registro sai na saída de erros (`journalctl -u openmule` com systemd). `OPENMULE_LOG=debug` mostra
mais, e `OPENMULE_LOG_FORMAT=json` escreve um objeto JSON por linha.
