---
id: R-034
titre: "Générateurs guillochés et préréglages"
resume: "Rosette, grain d'orge, moiré, rose des vents, soleil, spirales, spirographe et clous de Paris, avec une quinzaine de préréglages et un tirage au hasard reproductible."
statut: specifiee
jalon: v1.4
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Offrir le répertoire classique du guillochage sur la couche de gravure : rosettes, grain d'orge, moiré, rose des vents, soleil, spirales, spirographe, clous de Paris. On part d'un préréglage puis on l'ajuste, comme sur un tour à guillocher. Inspiré des générateurs de Guilloché Atelier.

## Inclus

- Générateurs rayonnants, centrés sur le centre du masque ou un point déplaçable :
  - **Rosette** : cercles qui respirent, r(θ) = R₀ + k·d + A·sin(nθ + k·α). Réglages : nombre de lobes n, amplitude A, écart d, déphasage α, amortissement vers le centre, seconde harmonique (amplitude, rang).
  - **Grain d'orge** : deux familles d'ondes opposées, ± A·sin(nθ + k·α).
  - **Moiré** : deux familles de fréquences n et n + s, symétrie s de 1 à 4, centre dégagé.
  - **Rose des vents** : r = R + A·|cos(nθ)|^p, rotation.
  - **Soleil** : N rayons, torsion (rayons en spirale), ondulation (amplitude, longueur d'onde).
  - **Spirales** : N spirales d'Archimède ou logarithmiques (option nombre d'or), modulation, sens contraire en option.
  - **Spirographe** : hypotrochoïde ou épitrochoïde de rapport P / Q, copies tournées, réduction et rotation par copie.
- Générateur rectiligne : **Clous de Paris**, deux familles de droites croisées, en cellules carrées ou en losanges d'angle réglable.
- **Préréglages** de la couche de gravure : au moins quinze (médaillon grain d'orge, couronne des minutes, rosette des heures, soleil, spirale dorée, spirographe 10:3, clous de Paris, tapisserie, moiré à 2, 3 ou 4 symétries…). Ils sont appliqués au masque en cours et décrits en FR et EN.
- Bouton **Au hasard** : tire des réglages plausibles avec une graine affichée, ce qui le rend reproductible.
- Avertissement à code stable si deux traits voisins sont plus proches que l'épaisseur d'outil, avec la plus petite distance mesurée. Rien n'est corrigé en silence.
- Documentation : lignes ENG dans FEATURES, formules dans l'ADR de la gravure, textes FR / EN.

## Hors périmètre

- Tour à guillocher simulé (cames et rosettes mécaniques réelles).
- Harmonographe, courbes de Lissajous : idée à part.
- Composition libre de générateurs par une formule saisie : la disposition Script en tient lieu pour les perforations ; pour la gravure, idée à part.

## Dépendances

- R-033 (couche de gravure).

## Critères d'acceptation

- Rosette, n = 12, amplitude nulle : cercles concentriques espacés de d (test, au micron).
- Rose des vents, n = 8 : seize maxima de rayon par tour (test).
- Spirographe, P / Q = 10 / 3 : courbe fermée, premier et dernier points confondus à 0,001 mm (test).
- Spirale logarithmique, option nombre d'or : le rayon est multiplié par φ à chaque quart de tour (test).
- Chaque préréglage produit des traits sans erreur, dans un cadran de 40 mm comme sur une plaque de 200 × 150 mm (test sur tous les préréglages).
- Même réglage et même graine pour « Au hasard » → même géométrie (test).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Parcourir les préréglages et dire lesquels garder, retoucher ou ajouter.
- Graver un cadran (rosette ou grain d'orge) et juger la finesse du rendu à l'atelier.
