---
id: R-048
titre: "Inspecteur de contrôleur épuré"
resume: "Seuls les canaux actifs sont dépliés, une ligne « Agir aussi sur » ajoute un canal, et les contrôleurs peuvent être renommés."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Alléger l'inspecteur d'un contrôleur : aujourd'hui, chaque canal inactif affiche sa section avec « N'agit pas sur ce canal » et une case « Actif », ce qui noie les réglages utiles.

## Inclus

- Seuls les canaux actifs du contrôleur ont une section dépliée ; une ligne « Agir aussi sur : Espacement · Angle · Forme · Gravure » (puces cliquables) active un canal supplémentaire en une action.
- Désactiver un canal se fait depuis l'en-tête de sa section (bouton « Retirer de ce canal »), annulable.
- Les canaux sans objet pour la disposition courante ne sont pas proposés (ou atténués avec la raison en infobulle).
- Nom du contrôleur modifiable (« Point 1 » → « Centre »), affiché dans les listes et sur le canevas ; champ facultatif du projet, absent par défaut.

## Hors périmètre

- Copier les réglages d'un canal vers un autre.

## Dépendances

- R-044 (navigation) si les noms des canaux changent ; sinon aucune.

## Critères d'acceptation

- Un contrôleur qui n'agit que sur la Taille affiche une seule section de canal et la ligne « Agir aussi sur » (capture et test DOM).
- Activer puis retirer un canal est une étape d'annulation chacun.
- Renommer un contrôleur se retrouve après enregistrement et réouverture du projet ; un projet sans nom reste identique (empreintes figées vertes).
- `cargo test --workspace`, `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Poser un contrôleur qui agit sur deux canaux et dire si l'inspecteur est plus clair.
