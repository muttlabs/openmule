# Reti, VPN e velocità

openmule usa due reti insieme: **eD2K**, con i server, e **Kad**, senza.

## Server

openmule scarica un elenco di server al primo avvio e si connette a uno. In **Rete** puoi
connetterti a un altro, aggiungerne uno con il suo indirizzo o un intero elenco con l’URL del suo
`server.met`. Puoi anche incollare un link `ed2k://|server|…`.

Attenzione agli elenchi di siti sconosciuti: alcuni server spiano o annunciano falsi.

## Kad

Si connette da solo e non ti chiede nulla. Se non trova contatti, controlla
*URL di bootstrap Kad (nodes.dat)* in **Impostazioni → Avanzate**.

## Porte

Di norma TCP 4662 e UDP 4672. Puoi cambiarle in **Impostazioni → Rete e porte**, o chiedere
*Nuove porte casuali a ogni avvio*, che richiede un router che apra le porte da solo. Il simbolo ↻
segna le impostazioni che richiedono un riavvio.

## Offuscamento

*Nascondi il mio traffico ai filtri semplici* è attivo di norma e funziona come in eMule e aMule. Evita che
alcuni operatori ti rallentino; non ti rende anonimo. *Parla solo con client che nascondono il loro traffico* rifiuta tutti gli altri, quindi avrai meno fonti.

## VPN

Scrivi l’indirizzo IPv4 della VPN in *Indirizzo di rete da usare*. Tutto il traffico eD2K e Kad passa
allora da lì. Se la VPN cade, openmule ferma tutto invece di usare la tua connessione normale, e
riprende quando l’indirizzo torna.

## Proxy

*Proxy* accetta indirizzi `socks5://` e `http://`, con `user:password@` se serve. Copre solo TCP: Kad
e il resto del traffico UDP vanno diretti. Per la privacy, usa una VPN.

## IPv6

Attivo di norma, tranne con un proxy o un indirizzo di rete fisso. Aiuta soprattutto con un Low ID.

- openmule chiede al router di aprire le porte anche per IPv6. Se il router non può, consentile nel suo
  firewall IPv6.
- Il tuo indirizzo IPv6 viene dato agli altri solo quando si sa che funziona. Puoi cambiarlo in
  *Condividi il mio indirizzo IPv6*.
- I server e la stessa Kad usano ancora IPv4.

## Altri computer in casa

Con *Trova openmule nella mia rete locale* attivo su entrambi, due computer scaricano l’uno dall’altro
alla massima velocità, senza usare la connessione a internet, i limiti o la coda. Gli altri vedono che
usi openmule, non cosa condividi. Usa la porta UDP 5353.

## Velocità

In **Impostazioni → Banda** puoi scegliere un’opzione pronta o i tuoi limiti; `0` significa
nessuno. Se la navigazione rallenta mentre openmule è attivo, limita l’invio a circa l’80 % di quello
che dà la tua connessione.

Salva i limiti come profilo, per esempio *Notte*, e passa da un profilo all’altro dalla barra in alto.

Più in basso, **Orario** cambia profilo da solo: *Notte* dalle 23:00 alle 08:00, o *Lavoro* nei giorni
feriali. Il resto del tempo valgono i tuoi limiti di sempre, e un profilo scelto dalla barra in alto
resta fino al prossimo cambio dell’orario.
