# Accès à distance

Le service et l’image Docker offrent une interface web sur le port 4680, qui fonctionne sur
ordinateur, tablette et téléphone. Avec Docker, elle est prête. Le service ne répond que sur sa
propre machine tant que vous n’en décidez pas autrement.

## L’ouvrir à d’autres appareils

1. Mettez l’adresse `0.0.0.0:4680` : dans **Réglages → Accès à distance**, avec
   `api_bind = "0.0.0.0:4680"` dans `openmule.toml`, ou avec `OPENMULE_API_BIND`.
2. Redémarrez openmule. Il crée un jeton d’accès et l’écrit dans le journal et dans `openmule.toml`
   (`api_token`). Vous pouvez aussi choisir le vôtre.
3. Ouvrez `http://<host>:4680` sur l’autre appareil et saisissez le jeton.

## Depuis l’application de bureau

L’application de bureau peut piloter un autre openmule : **Réglages → Connexions →
Un autre openmule…**. Donnez-lui un nom, par exemple *NAS*, pour passer de l’un à l’autre.

## Jetons d’accès

Le jeton principal peut tout faire. Dans **Réglages → Accès à distance → Jetons d’accès**,
vous pouvez en créer d’autres pour chaque personne, application ou tableau de bord, et les révoquer
un par un :

| Droits | Permet de |
|---|---|
| Lecture seule | voir les listes et l’état, mais pas ouvrir de fichiers |
| Utilisation (télécharger, rechercher…) | aussi chercher, télécharger, mettre en pause, connecter et lire des fichiers |
| Tout | aussi changer les réglages et les jetons, et renommer, déplacer ou supprimer des fichiers |

Un jeton n’est montré qu’une fois, à sa création.

## Hors de chez vous

L’interface web utilise HTTP sans chiffrement : n’ouvrez donc pas le port 4680 à internet. Utilisez
un VPN vers votre réseau (WireGuard, Tailscale…) ou un proxy inverse avec HTTPS. Avec
[Caddy](https://caddyserver.com), trois lignes suffisent :

```
openmule.example.com {
    reverse_proxy 127.0.0.1:4680
}
```

Avec un proxy, définissez toujours un jeton d’accès : ses requêtes viennent de la même machine.
