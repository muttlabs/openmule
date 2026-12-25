# App desktop

L’app desktop contiene tutto: la installi e sei a posto. Scaricala dalla pagina delle
[versioni](https://github.com/muttlabs/openmule/releases). Le versioni come `0.2.0-rc.1` sono di
prova; scegli l’ultima normale, a meno che tu non voglia aiutare a provarle.

Gli installer non sono firmati con i certificati a pagamento di Apple o Microsoft, che costano
centinaia di dollari l’anno, quindi il sistema ti chiede di confermare il primo avvio.

## Windows

Windows 10 e 11.

1. Scarica `openmule_<version>_x64-setup.exe`, oppure `_arm64-setup.exe` per i dispositivi Arm. Per
   x64 c’è anche un `.msi`, per le installazioni gestite.
2. Avvialo. Se SmartScreen dice *PC protetto da Windows*, fai clic su **Ulteriori informazioni** e
   poi su **Esegui comunque**.
3. Consenti openmule nel firewall di Windows quando lo chiede, sulle reti private e pubbliche, così
   gli altri possono raggiungerti.

L’installer aggiunge Microsoft Edge WebView2 se manca.

## macOS

1. Scarica `openmule_<version>_aarch64.dmg` per Apple silicon (M1 e successivi) o `_x64.dmg` per
   Intel.
2. Aprilo e trascina **openmule** in **Applicazioni**.
3. Apri openmule. macOS dice che non può verificare lo sviluppatore: fai clic su **Fine**, vai in
   **Impostazioni di Sistema → Privacy e sicurezza**, scorri in basso e fai clic su
   **Apri comunque**.

Lo fai una volta sola. Se macOS dice che l’app *è danneggiata e non può essere aperta*, esegui questo
nel Terminale e riaprila:

```sh
xattr -dr com.apple.quarantine /Applications/openmule.app
```

## Linux

| Formato | Per | Installazione |
|---|---|---|
| `.AppImage` | qualsiasi distribuzione | `chmod +x openmule_*.AppImage`, poi avvialo |
| `.deb` | Debian, Ubuntu, Mint… | `sudo apt install ./openmule_*.deb` |
| `.rpm` | Fedora, openSUSE… | `sudo dnf install ./openmule-*.rpm` |

L’app ha bisogno di WebKitGTK 4.1; i pacchetti `.deb` e `.rpm` lo installano.

## Chiudere e uscire

Quando chiudi la finestra, openmule resta nell’area di notifica (la barra dei menu su macOS) e i
download continuano. Per fermarlo, scegli **Quit** nel menu della sua icona.

Dopo il primo avvio, i link `ed2k://` su cui fai clic nel browser si aprono in openmule.

In **Impostazioni → Generale** puoi far aprire openmule da solo quando accedi, nell’area di notifica, e
tenere sveglio il computer durante i trasferimenti.

Prosegui con [Primi passi](first-steps.md).
