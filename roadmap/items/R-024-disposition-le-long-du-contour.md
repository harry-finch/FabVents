---
id: R-024
titre: "Disposition Le long du contour"
resume: "Rangées de perforations parallèles au contour de la zone utile, y compris un contour libre importé."
statut: specifiee
jalon: v1.2
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Faire suivre aux perforations la forme de la pièce : des rangées parallèles au contour, de plus en plus petites vers l'intérieur. C'est surtout utile avec un contour libre importé, que les grilles ne suivent pas. Inspiré de « Along Bounds » (HoleSnap Mesh).

## Inclus

- Nouvelle disposition **Le long du contour** : rangées obtenues par décalages successifs, vers l'intérieur, du contour de la zone utile (plaque moins la marge, ou zone perforée si elle est définie).
- Réglages : pas entre rangées (mm), espacement le long d'une rangée (mm, base du canal Espacement), nombre maximal de rangées (0 : jusqu'au remplissage), décalage d'un demi-espacement une rangée sur deux, orientation des formes selon la rangée.
- Option **Contourner les éléments de plaque** : les rangées font aussi le tour des trous de fixation et des zones réservées (avec leur garde).
- Sur une rangée fermée, les perforations sont réparties régulièrement, comme sur les anneaux.
- Une rangée qui se scinde en plusieurs boucles (contour en haltère, par exemple) donne une rangée par boucle.
- Canaux Taille, Angle et Forme comme pour les autres dispositions.
- Projet : nouvelle disposition ; les projets existants se lisent tels quels.
- Documentation : ligne LAY dans FEATURES, textes FR / EN.

## Hors périmètre

- Rangées vers l'extérieur du contour.
- Coins vifs conservés : les décalages arrondissent les coins, comme un décalage d'outil.

## Dépendances

Aucune.

## Critères d'acceptation

- Plaque rectangulaire de 200 × 150 mm, marge 6 mm, pas 8 mm : chaque perforation de la rangée k est à 6 + 8k mm du bord (± 0,01) (test).
- Contour libre importé (SVG du jeu de tests) : aucune perforation hors de la zone utile, rangées à distance constante du contour (test).
- Contourner les éléments de plaque : aucune perforation dans la garde d'un trou de fixation (test).
- Contour importé de 5 000 sommets : calcul en moins de 2 s dans le navigateur.
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Importer un contour libre et le remplir le long du contour, puis juger le rendu.
