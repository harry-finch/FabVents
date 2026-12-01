# Exemple : un logo dont le contour change de forme

Projet : [logo-contour.fabvents.json](logo-contour.fabvents.json) (à ouvrir par **Fichier › Ouvrir**, ou `fabvents info docs/exemples/logo-contour.fabvents.json`).

Une plaque de 180 × 180 mm perforée en grille hexagonale (pas de 6 mm, trous ronds de 3,4 mm) porte un logo : un anneau barré, importé comme **image** (120 × 120 px, posée sur 120 × 120 mm). Le même contrôleur Image agit sur deux canaux, chacun avec ses réglages :

| Canal | Source | Réglages | Effet |
| --- | --- | --- | --- |
| **Taille** | Luminance | cible 4,6 mm, **seuil 128** | dans le logo, des trous de 4,6 mm ; ailleurs, 3,4 mm ; deux tailles seulement, sans demi-teinte |
| **Forme** | **Contours** | cible 100 %, **épaisseur 4 mm** | le long du contour du logo, les trous deviennent des étoiles (forme cible) ; dans les aplats, ils restent ronds |

Le logo se lit ainsi deux fois : par la taille des trous (sa surface) et par leur forme (son contour).

## Refaire l'exemple

1. Plaque, disposition Grille, forme Cercle ; dans **Forme**, choisir une forme cible (Étoile).
2. Onglet **Taille** : outil Image (`I`), importer le logo. Dans l'inspecteur, **Réglages de l'image › Seuil** 128.
3. Onglet **Forme** : cocher **Actif** pour le même contrôleur, **Source › Contours**, **Épaisseur** 3 à 5 mm, cible 100 %.
4. Sélectionner le contrôleur : le canevas montre l'image traitée (le contour en sombre) sous les perforations.

## Conseils

- Un logo terne ou photographié : rapprocher **Noir** et **Blanc** (niveaux) pour étaler ses tons, puis régler le **Seuil** ; le **Gamma** éclaircit (> 1) ou assombrit (< 1) les tons moyens.
- L'épaisseur des contours se compte de part et d'autre du contour : avec un pas de 6 mm, 4 mm touchent une rangée de trous ; 8 mm, deux.
- Un contour faible (dégradé) agit moins loin qu'un contour franc. Un **Seuil** en mode Contours ne garde que les contours plus forts que ce niveau, en tout ou rien.
- **Inverser** en mode Contours : les aplats atteignent la cible, le contour garde la valeur de base.

L'ordre des réglages (niveaux, gamma, seuil, puis inversion et contraste) et le calcul des contours sont décrits dans [ADR-0006](../adr/0006-options-des-controleurs.md).
