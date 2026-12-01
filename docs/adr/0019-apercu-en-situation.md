# ADR-0019 : Aperçu en situation sur photo

Status: Accepted
Date: 2026-12-01

## Context

R-032 pose la plaque en perspective sur la photo d'un mur, d'une façade ou d'un meuble (quatre coins déplaçables), avec une matière (couleur unie ou aspect nommé : bois clair, bois foncé, acier, acrylique blanc, acrylique noir) et un fond vu à travers les perforations (photo, couleur unie, rétroéclairage d'intensité réglable), et exporte un PNG à la résolution de la photo. Exigences : `fabvents-core` n'est pas touché (aucune IO) ; une photo de 4 000 × 3 000 px et un motif de 2 000 trous se manipulent sans saccade ; les perforations restent alignées sur un rectangle de la photo quand les coins y sont posés ; la photo et le placement sont repris au lancement sans entrer dans le fichier de projet ; aucune couleur d'interface en dur.

## Decision

- **Tout dans l'interface** : le moteur fournit déjà la géométrie à dessiner (contour de la plaque, cercles, polygones et découpes, en mm) ; l'interface la pose sur la photo. Aucun changement de format ni du moteur.
- **Homographie** (`ui/src/lib/homography.ts`, module TypeScript pur, testé par `npm test`) : rectangle de la plaque (mm, Y vers le haut) → quatre coins (px de la photo, Y vers le bas), système 8 × 8 résolu par Gauss à pivot partiel après normalisation de Hartley ; composée avec la vue (échelle, décalage). Les coins doivent former un quadrilatère convexe ; sinon la plaque n'est pas posée et la vue le dit (pas de rendu replié en silence).
- **Rendu en Canvas 2D** (`situation-render.ts`), pas en WebGL : une seule pile de dessin pour la vue et l'export, le même modèle de couleurs que le canevas, aucune limite de taille de texture pour l'export.
  - *Contours exacts* : chaque point du contour et des polygones passe par l'homographie (une droite reste une droite : les rangées de trous restent alignées sur les bords du rectangle visé) ; points à moins de 0,5 px du précédent omis.
  - *Cercles* : ellipse tangente (cercle unité transformé par la jacobienne de l'homographie au centre, un seul appel par trou) quand elle s'écarte de moins de 0,2 px du cercle projeté, contrôlé sur deux diagonales opposées ; sinon polygone projeté point par point, flèche sous 0,25 px. Le bord des trous est net à toute résolution.
  - *Matière* : texture procédurale de l'aspect, déterministe (bruit de valeur haché), calculée dans le repère de la plaque à l'échelle réelle (`materials.ts`, données de rendu, pas des jetons d'interface) ; posée par subdivision en 16 × 16 cases (40 × 40 à l'export), deux triangles par case, une transformation affine par triangle, triangles agrandis de 0,75 px contre les joints ; découpée par le contour (`destination-in`) puis percée par les perforations (`destination-out`, pair-impair comme le canevas). Couleur unie : un aplat.
  - *Fond* : photo (rien à dessiner), couleur sous la plaque, ou rétroéclairage : lumière sous la plaque, face avant assombrie (la matière multipliée par elle-même), halo autour des trous flouté au quart de la résolution (le flou d'ombre du Canvas 2D coûte cher en pleine résolution) et ajouté en mode `screen`.
- **Deux résolutions** : la vue travaille sur une copie de la photo réduite à 2 560 px de côté, dessinée à l'échelle de la vue et gardée en cache (glisser un coin ne la redessine pas) ; l'export décode la photo entière (orientation EXIF appliquée) et rend la scène à sa résolution, téléchargée dans le navigateur, fenêtre d'enregistrement native dans l'application de bureau (`deliver`, comme les autres exports).
- **Persistance** (`situation.svelte.ts`) : la photo (fichier d'origine) et le placement dans IndexedDB (base `fabvents`, magasin `situation`, clés `photo` et `placement`), une photo de 4 000 × 3 000 px dépassant souvent le quota de localStorage ; la matière et le fond dans `fabvents.situation.v1` (préférence du poste) ; le mode d'affichage dans `fabvents.prefs.v1`. Ouvrir un autre projet (nouveau, exemple, gabarit, fichier) incrémente `store.projectSeq`, qui efface photo et placement ; le panneau le dit. Un échec d'écriture est signalé (la photo ne sera pas reprise).
- **Interface** : sélecteur Plan / En situation dans la barre d'application (un mode de l'espace de travail ; la barre d'outils du canevas est déjà comprimée par paliers à 1 440 px). En situation, la photo remplace le canevas, le panneau de la photo remplace l'inspecteur, le panneau du motif reste à gauche (le rendu suit le projet en direct) ; la barre d'outils garde changer de photo, replacer, annuler / rétablir et cadrer. L'export reste dans le menu Exporter (seule action principale) et dans le panneau.

## Alternatives considered

- **WebGL** (photo et texture en textures, homographie dans le nuanceur) : perspective exacte de la texture et rapide, mais deux chemins de rendu (WebGL pour la vue, autre chose pour un export plus grand que la taille maximale de texture), contours des trous à anticrénelage moins maîtrisé, et un second modèle de couleurs à relire au changement de thème. Le Canvas 2D atteint 8 ms par image pour 2 235 trous sur un canevas de 1 700 × 1 600 px (Chrome sans GPU).
- **Polygone projeté pour chaque cercle** : exact, mais 27 ms par image pour 2 235 trous (un appel `lineTo` par point) contre 1 ms en ellipses tangentes, dont l'écart est contrôlé.
- **Texture plaquée sans subdivision** (une seule transformation affine) : la matière glisserait par rapport aux trous en perspective forte.
- **Photo dans le fichier de projet** : la spécification veut un projet léger ; la photo est une donnée du poste.
- **localStorage** : quota de quelques Mo, dépassé par une photo d'appareil.

## Consequences

La photo et le placement ne suivent pas le projet d'un poste à l'autre ; le rendu reste un aperçu (pas d'ombre portée, d'éclairage physique ni d'épaisseur). La texture est affine par triangle (écart de perspective négligeable à 16 × 16 cases) et un peu douce à l'export d'une très grande plaque (2 048 px de texture au plus) ; les contours, eux, sont nets. Un export plus grand que ce que le navigateur accepte pour un canevas échoue avec un message, sans réduction silencieuse.

## Validation

`npm test` (`homography.test.ts`, 10 tests : coins, inverse, droites conservées et points d'un bord sur le côté du quadrilatère, rectangle → affine, centre = intersection des diagonales, composition avec la vue, cas dégénérés, triangle affine, convexité, nombre de côtés d'un cercle). Mire du jeu de tests ([`ui/test/mire.mjs`](../../ui/test/mire.mjs), damier 600 × 400 mm vu en perspective sur une photo de 4 000 × 3 000 px) et contrôle à l'œil : [validation/apercu-en-situation.md](../validation/apercu-en-situation.md).
