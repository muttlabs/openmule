# Conseguir um High ID

Os outros só podem se conectar a você se as suas portas estiverem abertas. No eD2K isso se chama **High
ID**; na Kad, estar **aberto** em vez de atrás de um firewall. Com um Low ID você também baixa, mas de
menos fontes e mais devagar.

A barra de baixo e a página **Rede** mostram qual você tem.

## O que fazer

1. **Deixe o openmule abrir as portas.** *Abrir portas no roteador automaticamente* vem ativado, em
   **Configurações → Rede e portas**. A maioria dos roteadores domésticos aceita (UPnP, PCP ou
   NAT-PMP), mas em alguns é preciso ativar o UPnP.
2. **Ou abra você mesmo.** No redirecionamento de portas do roteador, envie **TCP 4662** e **UDP 4672**
   para o computador que roda o openmule. **Rede** mostra as portas em uso, caso você as tenha
   mudado.
3. **Permita o openmule no firewall** do computador.
4. **Reconecte-se** ao servidor: ele decide o seu ID quando você se conecta.

Com o Docker, veja as notas na [página dele](docker.md).

A página **Rede** verifica sua conexão e diz o que fazer; **Testar de novo** repete os testes. Nenhum
serviço externo é necessário: o servidor e outros usuários do Kad tentam chegar às suas portas.

## Quando não é possível

Alguns provedores colocam muitos clientes atrás de um só endereço (CGNAT), e aí nenhum ajuste no
roteador resolve.

O openmule tenta passar sozinho, e com alguns provedores consegue um High ID para você. Quando você está
há algum tempo com Low ID, ele pergunta a um servidor STUN público qual porta o provedor lhe dá, informa
essa porta às redes e mantém a conexão aberta. O servidor STUN vê o seu endereço IP e nada mais. Para
evitar isso, desative *Atravessar o endereço compartilhado do meu provedor* em
**Configurações → Rede e portas**.

Se não bastar, você pode pedir ao provedor um endereço IPv4 público, ou usar uma VPN que redirecione
portas. Fora isso:

- **IPv6** muitas vezes funciona quando o IPv4 não funciona. Já vem ativado; veja
  [Redes, VPN e velocidade](network.md).
- **Ligar Low IDs entre si** permite que dois usuários com Low ID se alcancem com a ajuda de um
  servidor ou da Kad. Precisa da Kad ativada, funciona com a maioria dos roteadores domésticos e é
  compatível com versões recentes de outros clientes.
