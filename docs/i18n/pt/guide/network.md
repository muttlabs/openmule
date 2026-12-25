# Redes, VPN e velocidade

O openmule usa duas redes ao mesmo tempo: **eD2K**, com servidores, e **Kad**, sem eles.

## Servidores

O openmule baixa uma lista de servidores na primeira vez e se conecta a um. Em **Rede** você pode
se conectar a outro, adicionar um pelo endereço ou uma lista inteira pela URL do `server.met` dela.
Colar um link `ed2k://|server|…` também funciona.

Cuidado com listas de sites desconhecidos: alguns servidores espionam ou anunciam falsos.

## Kad

Ela se conecta sozinha e não precisa de nada seu. Se não encontrar contatos, confira
*URL de bootstrap do Kad (nodes.dat)* em **Configurações → Avançado**.

## Portas

TCP 4662 e UDP 4672 por padrão. Você pode mudá-las em **Configurações → Rede e portas**, ou pedir
*Novas portas aleatórias a cada início*, o que exige um roteador que abra as portas sozinho. O símbolo ↻
marca as configurações que precisam de reinício.

## Ofuscação

*Esconder meu tráfego de filtros simples* vem ativado e funciona como no eMule e no aMule. Evita que
alguns provedores deixem você lento; não torna você anônimo. *Falar só com clientes que ocultam o tráfego* recusa todos os outros, então você terá menos fontes.

## VPN

Escreva o endereço IPv4 da VPN em *Endereço de rede a usar*. Todo o tráfego de eD2K e Kad passa então
por ela. Se a VPN cair, o openmule para tudo em vez de usar sua conexão normal, e continua quando o
endereço volta.

## Proxy

*Proxy* aceita endereços `socks5://` e `http://`, com `user:password@` se precisar. Só cobre TCP: a Kad e
o resto do tráfego UDP vão direto. Para ter privacidade, use uma VPN.

## IPv6

Vem ativado, exceto com um proxy ou um endereço de rede fixo. Ajuda principalmente com um Low ID.

- O openmule pede ao roteador que abra as portas também para IPv6. Se o roteador não puder, permita-as no
  firewall IPv6 dele.
- Seu endereço IPv6 só é dado aos outros quando se sabe que funciona. Isso se muda em
  *Partilhar o meu endereço IPv6*.
- Os servidores e a própria Kad ainda usam IPv4.

## Outros computadores em casa

Com *Encontrar o openmule na minha rede local* ativado nos dois, dois computadores baixam um do outro em
velocidade máxima, sem usar sua conexão com a internet, seus limites nem a fila. Os outros veem que você
usa o openmule, não o que compartilha. Usa a porta UDP 5353.

## Velocidade

Em **Configurações → Banda** você pode escolher uma opção pronta ou os seus próprios limites; `0`
significa nenhum. Se a navegação ficar lenta com o openmule rodando, limite o envio a cerca de 80 % do
que a sua conexão dá.

Salve os limites como perfil, por exemplo *Noite*, e troque de perfil pela barra de cima.

Mais abaixo, **Horário** troca de perfil sozinho: *Noite* das 23:00 às 08:00, ou *Trabalho* nos dias
úteis. No resto do tempo valem seus limites de sempre, e um perfil escolhido na barra de cima fica até a
próxima mudança do horário.
