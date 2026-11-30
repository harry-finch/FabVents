---
id: R-032
titre: "Aperçu en situation sur photo"
resume: "Poser la plaque en perspective sur la photo d'un mur ou d'un meuble, avec la matière, le fond ou un rétroéclairage, et exporter l'image."
statut: specifiee
jalon: v1.3
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Voir le panneau en place avant de le découper : sur la photo d'un mur, d'une façade, d'un meuble ou d'un caisson. Pour un claustra ou une grille décorative, c'est souvent ce qui décide du motif, et un rendu montre au client ce qu'il aura. Inspiré du photomontage annoncé par MuralDXF, sans passer par un service d'IA.

## Inclus

- Mode **En situation** dans l'interface : importer une photo (JPEG, PNG) et y poser la plaque en déplaçant ses quatre coins, ce qui tient compte de la perspective.
- **Matière** : couleur unie choisie par l'utilisateur, ou l'un des aspects proposés (bois clair, bois foncé, acier, acrylique blanc, acrylique noir).
- **Fond** : à travers les perforations, la photo d'origine, une couleur unie, ou un **rétroéclairage** (les trous lumineux, d'intensité réglable).
- Le motif se met à jour en direct quand on change de réglage dans les autres onglets.
- **Exporter l'image** : PNG à la résolution de la photo.
- La photo et le placement sont gardés dans la reprise automatique du poste (EXP-04), pas dans le fichier de projet, qui reste léger. Ils sont perdus si l'on ouvre un autre projet, et le panneau le dit.
- Tout le rendu se fait dans l'interface : `fabvents-core` n'est pas touché (aucune IO).
- Couleurs de l'interface autour de l'aperçu issues des jetons. Les couleurs de matière sont des données de l'utilisateur ou des aspects nommés, pas des couleurs d'interface.
- Documentation : ligne UX dans FEATURES, textes FR / EN.

## Hors périmètre

- Ombres portées du motif sur le mur, éclairage physique, rendu 3D.
- Placement sur une surface courbe (R-010, abandonné).
- Photomontage par IA, filigrane.

## Dépendances

Aucune.

## Critères d'acceptation

- Une photo de 4 000 × 3 000 pixels se charge, et le déplacement d'un coin se redessine sans saccade visible avec un motif de 2 000 trous.
- Avec les quatre coins posés sur un rectangle de la photo, les perforations restent alignées sur ses bords (contrôle à l'œil sur une photo de mire du jeu de tests).
- Le PNG exporté a la résolution de la photo.
- Recharger l'application rend la photo et le placement.
- Aucune couleur en dur dans les composants (contrôle de `npm run check` et relecture).
- `npm run check` et `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Poser un claustra sur une photo de mur de chez vous et juger le réalisme du rendu.
- Essayer le rétroéclairage sur un caisson et juger le rendu.
