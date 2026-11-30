---
id: R-015
titre: "Contrôleur Bruit et dispersion"
resume: "Un contrôleur Bruit qui fait varier doucement taille, espacement, angle ou forme sur toute la plaque, et une dispersion aléatoire trou par trou, reproductibles par leur graine."
statut: specifiee
jalon: v1.1
cree: 2026-11-30
maj: 2026-11-30
livree:
---

## But

Donner un aspect organique à n'importe quel motif sans placer des dizaines de contrôleurs à la main. Deux outils complémentaires : le **bruit**, qui fait varier doucement taille, espacement, angle ou forme sur toute la plaque, et la **dispersion**, qui fait varier chaque perforation indépendamment de ses voisines. Les deux sont reproductibles par leur graine. Inspiré du contrôle « noise » de HoleSnap Mesh et des variations aléatoires de MuralDXF.

## Inclus

- Nouveau type de contrôleur **Bruit**, ajouté depuis la barre d'outils du canevas comme les autres. Il couvre toute la plaque, sans portée, comme l'image.
- Il agit sur tous les canaux (Taille, Espacement, Angle, Forme). Sa cible est la valeur atteinte aux maxima du bruit, et il se mélange aux autres contrôleurs selon la règle actuelle (ADR-0004).
- Réglages du bruit : échelle (mm, taille des motifs du bruit), octaves (1 à 6), contraste (comme pour l'image), inverser, graine, décalage X / Y (fait glisser le bruit sans en changer l'aspect).
- Options existantes disponibles : seuil franc, pas d'angle, angle symétrique, disparition aléatoire (canal Taille).
- Bruit continu et lissé (type Perlin ou simplex), calculé dans `fabvents-core`, identique en natif et en WebAssembly.
- Aperçu : le contrôleur sélectionné affiche son bruit en niveaux de gris sous le motif, avec des couleurs issues des jetons.
- **Dispersion** : réglage de la forme (onglet Forme), valable pour toutes les dispositions qui placent des formes. Variation aléatoire de la taille (± %), de l'angle (± degrés) et de la position (± mm), tirée trou par trou, avec une graine.
- La dispersion s'applique après les canaux. Un trou qu'elle rend trop petit est retiré, compté et signalé ; un chevauchement qu'elle crée est détecté comme aujourd'hui.
- Une valeur hors domaine (échelle ≤ 0, octaves hors 1 à 6, dispersion de taille ≥ 100 %) donne une erreur du moteur à code stable, jamais un bridage.
- Projet : nouveau type de géométrie de contrôleur et champs de dispersion, lus par la CLI et le serveur MCP. Les projets existants se lisent tels quels.
- Documentation : lignes FLD et SHP dans FEATURES, ADR-0004 complété, textes FR / EN.

## Hors périmètre

- Bruit cellulaire (Worley), bruit animé.
- Bruit limité à une zone : on le combine avec un autre contrôleur, ou on utilise l'image.
- Dispersion des cellules de Voronoï, des rubans de lignes fluides et des générateurs de la v1.2 (ils ont leur propre graine).
- Turbulence des lignes fluides (R-025, qui réutilise ce bruit).

## Dépendances

Aucune.

## Critères d'acceptation

- Même projet, même graine → même géométrie, au micron (test), en natif comme en WebAssembly (empreinte de la géométrie comparée).
- Le poids du bruit reste dans [0, 1] quels que soient le contraste et les octaves (test sur 10 000 points).
- Invariance d'échelle : la valeur en (x, y) avec l'échelle s égale la valeur en (2x, 2y) avec l'échelle 2s (test).
- Changer la graine change le motif ; changer le décalage le fait glisser (test).
- Dispersion de taille ± 20 % sur 2 000 trous : toutes les tailles dans [0,8 ; 1,2] × la taille du canal, moyenne à ± 2 % (test). Dispersion nulle → géométrie identique à la v1.0 (non-régression).
- Une grille hexagonale de 2 000 trous avec un bruit à 4 octaves sur la taille se recalcule pendant le glissement d'un curseur sans saccade visible.
- Échelle 0 → erreur à code stable, affichée dans l'interface.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `npm run check` sans erreur.

## Vérifications de l'utilisateur

- Appliquer un bruit sur la taille d'une grille hexagonale et juger le rendu organique.
- Piloter l'angle de fentes par un bruit et juger le rendu.
- Disperser l'angle et la position d'une grille de feuilles et juger le rendu.
