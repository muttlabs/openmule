# Application de bureau

L’application de bureau contient tout : installez-la et c’est prêt. Téléchargez-la depuis la page
des [versions](https://github.com/muttlabs/openmule/releases). Les versions comme `0.2.0-rc.1` sont
des versions de test ; prenez la dernière version normale, sauf si vous voulez aider à tester.

Les installateurs ne sont pas signés avec les certificats payants d’Apple ou de Microsoft, qui
coûtent des centaines de dollars par an. Votre système vous demande donc de confirmer le premier
lancement.

## Windows

Windows 10 et 11.

1. Téléchargez `openmule_<version>_x64-setup.exe`, ou `_arm64-setup.exe` pour les appareils Arm. Il
   existe aussi un `.msi` pour x64, pour les installations gérées.
2. Lancez-le. Si SmartScreen affiche *Windows a protégé votre ordinateur*, cliquez sur
   **Informations complémentaires**, puis sur **Exécuter quand même**.
3. Autorisez openmule dans le pare-feu Windows quand il le demande, sur les réseaux privés et
   publics, pour que les autres puissent vous joindre.

L’installateur ajoute Microsoft Edge WebView2 s’il manque.

## macOS

1. Téléchargez `openmule_<version>_aarch64.dmg` pour Apple silicon (M1 et suivants) ou `_x64.dmg`
   pour Intel.
2. Ouvrez-le et glissez **openmule** dans **Applications**.
3. Ouvrez openmule. macOS indique qu’il ne peut pas vérifier le développeur : cliquez sur **OK**,
   allez dans **Réglages Système → Confidentialité et sécurité**, descendez et cliquez sur
   **Ouvrir quand même**.

Vous ne le faites qu’une fois. Si macOS indique que l’application *est endommagée et ne peut pas
être ouverte*, exécutez ceci dans Terminal puis rouvrez-la :

```sh
xattr -dr com.apple.quarantine /Applications/openmule.app
```

## Linux

| Format | Pour | Installation |
|---|---|---|
| `.AppImage` | toutes les distributions | `chmod +x openmule_*.AppImage`, puis lancez-le |
| `.deb` | Debian, Ubuntu, Mint… | `sudo apt install ./openmule_*.deb` |
| `.rpm` | Fedora, openSUSE… | `sudo dnf install ./openmule-*.rpm` |

L’application a besoin de WebKitGTK 4.1 ; les paquets `.deb` et `.rpm` l’installent.

## Fermer et quitter

Quand vous fermez la fenêtre, openmule reste dans la zone de notification (la barre des menus sur
macOS) et les téléchargements continuent. Pour l’arrêter, choisissez **Quit** dans le menu de son
icône.

Après le premier lancement, les liens `ed2k://` sur lesquels vous cliquez dans le navigateur
s’ouvrent dans openmule.

Dans **Réglages → Général**, openmule peut s’ouvrir tout seul à l’ouverture de session, dans la zone de
notification, et garder l’ordinateur éveillé pendant les transferts.

Ensuite : [Premiers pas](first-steps.md).
