# Aplicativo para computador

O aplicativo traz tudo: é só instalar. Baixe-o na página de
[versões](https://github.com/muttlabs/openmule/releases). Versões como `0.2.0-rc.1` são de teste;
escolha a última normal, a menos que queira ajudar a testar.

Os instaladores não são assinados com os certificados pagos da Apple ou da Microsoft, que custam
centenas de dólares por ano, então o sistema pede que você confirme a primeira abertura.

## Windows

Windows 10 e 11.

1. Baixe `openmule_<version>_x64-setup.exe`, ou `_arm64-setup.exe` para aparelhos Arm. Para x64 há
   também um `.msi`, para instalações gerenciadas.
2. Execute-o. Se o SmartScreen disser *O Windows protegeu o computador*, clique em
   **Mais informações** e depois em **Executar assim mesmo**.
3. Permita o openmule no Firewall do Windows quando ele perguntar, em redes privadas e públicas,
   para que os outros consigam chegar até você.

O instalador adiciona o Microsoft Edge WebView2 se ele faltar.

## macOS

1. Baixe `openmule_<version>_aarch64.dmg` para Apple silicon (M1 e posteriores) ou `_x64.dmg` para
   Intel.
2. Abra-o e arraste o **openmule** para **Aplicativos**.
3. Abra o openmule. O macOS diz que não pode verificar o desenvolvedor: clique em **OK**, vá em
   **Ajustes do Sistema → Privacidade e Segurança**, role para baixo e clique em
   **Abrir Mesmo Assim**.

Você só faz isso uma vez. Se o macOS disser que o aplicativo *está danificado e não pode ser aberto*,
execute isto no Terminal e abra-o de novo:

```sh
xattr -dr com.apple.quarantine /Applications/openmule.app
```

## Linux

| Formato | Para | Instalação |
|---|---|---|
| `.AppImage` | qualquer distribuição | `chmod +x openmule_*.AppImage` e execute-o |
| `.deb` | Debian, Ubuntu, Mint… | `sudo apt install ./openmule_*.deb` |
| `.rpm` | Fedora, openSUSE… | `sudo dnf install ./openmule-*.rpm` |

O aplicativo precisa do WebKitGTK 4.1; os pacotes `.deb` e `.rpm` o instalam.

## Fechar e sair

Ao fechar a janela, o openmule continua na bandeja do sistema (a barra de menus no macOS), e os
downloads seguem. Para pará-lo, escolha **Quit** no menu do ícone.

Depois da primeira abertura, os links `ed2k://` em que você clicar no navegador abrem no openmule.

Em **Configurações → Geral** você pode fazer o openmule abrir sozinho ao iniciar a sessão, na bandeja, e
manter o computador acordado durante as transferências.

A seguir: [Primeiros passos](first-steps.md).
