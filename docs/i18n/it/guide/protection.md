# Protezione

## Leecher

I leecher prendono senza dare, o barano per saltare la coda. Con *Proteggimi dai leecher* attivo
(di norma lo è), openmule:

- blocca per due ore chi cambia identità di continuo
- manda in fondo alla coda chi chiede senza sosta, e lo blocca se insiste

Puoi aggiungere le tue regole in **Impostazioni → Protezione**. Ognuna cerca un testo nel nome o
nel software del client, e poi lo blocca, non gli invia mai nulla o lo serve per ultimo. I computer
della tua rete locale non vengono mai puniti.

## Messaggi indesiderati

*Filtra i messaggi di spam* scarta i messaggi di sconosciuti che contengono link web e quelli che
arrivano a raffica. *Solo messaggi dagli amici* scarta tutti gli altri.

## Bloccare indirizzi

All’avvio openmule legge un filtro IP dal file `ipfilter.dat` nella
[cartella dei dati](updates.md), nello stesso formato di eMule. Vanno bene anche righe IPv6:

```
001.002.003.000 - 001.002.003.255 , 000 , descrizione
2001:db8::/32 , 000 , descrizione
```

## File pericolosi

- I [probabili falsi](searching.md) sono nascosti nei risultati di ricerca.
- openmule chiede prima di aprire un programma che hai scaricato.
- *Chiedi prima di riscaricare un file* ti avvisa per i file che hai già completato o annullato.

## Cosa vedono gli altri

Queste reti sono pubbliche. Gli altri vedono il tuo indirizzo IP, il tuo nome sulla rete e i file che
condividi. L’offuscamento nasconde il traffico solo ai filtri semplici. Se usi una VPN, vedi
[come legarci openmule](network.md).
