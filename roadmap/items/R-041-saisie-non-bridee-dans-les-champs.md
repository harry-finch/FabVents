---
id: R-041
titre: "Saisie non bridée dans les champs"
resume: "Une valeur tapée hors bornes est transmise au moteur et signalée telle quelle, au lieu d'être ramenée en silence au minimum."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Respecter la règle « rien n'est corrigé en silence » jusque dans les champs : aujourd'hui, taper −20 dans la largeur affiche 0, sans le dire, avant que le moteur ne signale l'erreur sur une valeur que l'utilisateur n'a pas tapée.

## Inclus

- Une valeur tapée au clavier est envoyée telle quelle au moteur, même hors des bornes du champ ; le moteur la signale (code stable, champ souligné, message dans l'inspecteur) avec la valeur réellement tapée.
- Les flèches, la molette et le défilement du libellé gardent leurs bornes (ce sont des gestes de réglage, pas des saisies).
- Les bornes purement techniques de l'interface qui n'ont pas d'équivalent dans le moteur sont recensées ; chacune reçoit une validation du moteur (code stable) ou est retirée.
- Documentation : règle ajoutée à la skill fab-design-system (interactions.md, champs numériques) et à ARCHITECTURE.

## Hors périmètre

- Les champs entiers (nombre de côtés, octaves…) : une saisie non entière reste arrondie, mais l'arrondi est affiché dans le champ.

## Dépendances

Aucune.

## Critères d'acceptation

- Taper −20 dans la largeur : le champ affiche −20, est souligné en rouge, et le message dit que −20 n'est pas accepté (test d'interface ou de composant).
- Les flèches au-dessous du minimum s'arrêtent au minimum (comportement inchangé).
- Recensement des bornes d'interface consigné dans le rapport, chaque borne justifiée ou remplacée par une validation du moteur.
- `cargo test --workspace`, `npm run check`, `npm test` sans erreur.

## Vérifications de l'utilisateur

- Taper une valeur négative ou nulle dans quelques champs et juger le message.
