# Ottenere un High ID

Gli altri possono connettersi a te solo se le tue porte sono aperte. Su eD2K si chiama **High ID**; su
Kad, essere **aperto** invece che dietro un firewall. Con un Low ID scarichi lo stesso, ma da meno
fonti e più lentamente.

La barra in basso e la pagina **Rete** mostrano quale hai.

## Cosa fare

1. **Lascia che openmule apra le porte.** *Apri automaticamente le porte del router* è attivo di
   norma, in **Impostazioni → Rete e porte**. La maggior parte dei router domestici lo
   permette (UPnP, PCP o NAT-PMP), ma in alcuni bisogna attivare UPnP.
2. **Oppure aprile tu.** Nell’inoltro delle porte del router, manda **TCP 4662** e **UDP 4672** al
   computer dove gira openmule. **Rete** mostra le porte in uso, se le hai cambiate.
3. **Consenti openmule nel firewall** del computer.
4. **Riconnettiti** al server: decide il tuo ID quando ti connetti.

Con Docker, vedi le note nella [sua pagina](docker.md).

La pagina **Rete** controlla la tua connessione e dice cosa fare; **Prova di nuovo** ripete le prove. Non
serve nessun servizio esterno: il server e altri utenti di Kad provano a raggiungere le tue porte.

## Quando non è possibile

Alcuni operatori mettono molti clienti dietro un solo indirizzo (CGNAT), e allora nessuna
impostazione del router serve.

openmule prova a passare da solo, e con alcuni operatori ti ottiene un High ID. Quando hai un Low ID da
un po’, chiede a un server STUN pubblico quale porta ti dà l’operatore, comunica quella alle reti e tiene
aperta la connessione. Il server STUN vede il tuo indirizzo IP e nient’altro. Per evitarlo, disattiva
*Attraversa l'indirizzo condiviso del mio operatore* in **Impostazioni → Rete e porte**.

Se non basta, puoi chiedere al tuo operatore un indirizzo IPv4 pubblico, o usare una
VPN che inoltri le porte. A parte questo:

- **IPv6** spesso funziona quando IPv4 non va. È attivo di norma; vedi
  [Reti, VPN e velocità](network.md).
- **Collega i Low ID tra loro** permette a due utenti con Low ID di raggiungersi con l’aiuto di
  un server o di Kad. Richiede Kad attivo, funziona con la maggior parte dei router domestici ed è
  compatibile con le versioni recenti di altri client.
