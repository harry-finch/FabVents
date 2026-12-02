# FabVents 1.1

Générateur de motifs de perforation paramétriques pour makers et fablabs : plaque, disposition, contrôleurs posés sur le canevas, mesures avant découpe, exports SVG, DXF, STEP et PNG. Sans compte ni abonnement.

La 1.1 ajoute une vingtaine de motifs, une couche de **gravure guillochée**, une **galerie**, un **aperçu en situation** sur photo et une interface revue de fond en comble. Les projets de la 1.0 s'ouvrent tels quels et donnent la même géométrie, au micron.

## Installer

- **macOS (Apple Silicon)** : ouvrir le `.dmg` et glisser FabVents dans Applications. Au premier lancement : clic droit sur l'application, puis Ouvrir (l'application n'est pas signée).
- **Windows** : lancer l'installeur (`-setup.exe` ou `.msi`). Si SmartScreen s'affiche : Informations complémentaires, puis Exécuter quand même (installeur non signé).
- **Linux** : `.AppImage` (le rendre exécutable) ou `.deb`.

## Nouveautés

### Motifs de perforation

- **Contrôleurs** : contrôleur **Bruit** (variation organique sur toute la plaque), **répétition** (bandes, vagues, ondes concentriques), **dispersion** aléatoire trou par trou.
- **Nouvelles dispositions** : **Maillage** (nid d'abeille à nervure réglée), **Rayons** (grilles de haut-parleur), **labyrinthe de Turing** (réaction-diffusion, rayures orientables), **nervures de feuille**, **Truchet**, **le long du contour** (rangées parallèles à un contour libre).
- **Variantes** : alternance en damier (vannerie, triangles alternés), grille ondulée, spirale logarithmique, anneaux polygonaux, **pas lié à la taille** (écart constant entre trous).
- **Formes** : anneau à ponts, losange, croix, chevron, ellipse, feuille, aux contours exacts dans le DXF et le STEP.
- **Raffinements** : lignes fluides avec turbulence, ondulation et tourbillon ; Voronoï étiré ; image avec niveaux, gamma, seuil et mode Contours.
- **Galerie** : 15 motifs prêts à l'emploi, adaptés à la plaque en cours (Fichier → Galerie, ou `fabvents template --list`).

### Gravure

- **Couche de gravure** : traits fins pour fraise en V, laser en vectoriel ou traceur, sur la zone utile, un cadran ou un tracé ; les traits évitent les perforations, sont ordonnés pour limiter les déplacements à vide, et le temps de gravure est estimé. DXF (calque `ENGRAVE`, écrit avant les découpes) et SVG, ou gravure seule.
- **Générateurs guillochés** : vagues (avec **distorsion** façon courbes de niveau), rosette, grain d'orge, moiré, rose des vents, soleil, spirales, spirographe, clous de Paris, **Truchet** à traits continus et **bord fermé** ; une trentaine de préréglages et un tirage au hasard reproductible.
- **Gravure modulée** par les contrôleurs (portrait guilloché à partir d'une image) et **perforations le long des courbes** guillochées.
- **Plaque sans perforation** : une case pour ne garder que la gravure.

### Interface

- **Aperçu en situation** : poser la plaque en perspective sur la photo d'un mur ou d'un meuble, choisir la matière, le fond ou un rétroéclairage, exporter l'image.
- **Ergonomie** (audit complet) : contrastes conformes AA, panneau Motif plus court (réglages avancés repliés avec un résumé), onglets Fixations et Morphing toujours à la même place, mesures toujours visibles et taux d'ouverture dans la barre d'état, sélecteurs de disposition et de générateur illustrés, contrôleurs nommés.
- **Clavier et accessibilité** : une tabulation par groupe et les flèches dedans, F6 entre les zones, messages annoncés aux lecteurs d'écran ; une valeur tapée hors bornes est signalée telle quelle, jamais corrigée en silence.
- **Export** : rappel des avertissements avant d'exporter (îlots, nervures fines), `⌘E` pour réexporter le dernier format ; aide réécrite et trois bulles au premier lancement.

### Ligne de commande et MCP

`fabvents template <motif>` applique un motif de la galerie, `fabvents engrave` ajoute ou règle une gravure ; le serveur MCP expose la galerie, la gravure et les nouveaux réglages, et son guide du format de projet est à jour.

## Limites connues

- Installeurs non signés (pas de certificat Apple ni Windows pour cette version).
- Gravure absente de l'export STEP ; DXF lourds pour les gravures très denses et STEP lourds pour le labyrinthe de Turing.
- Non vérifié à l'atelier : découpes et gravures réelles, imports dans Fusion 360, PrusaSlicer, SolidWorks et LightBurn.
- Non vérifié : VoiceOver ; dans l'application de bureau, le lien de l'aide vers la documentation et `⌘E` qui réécrit le fichier dans le dernier dossier d'export.
- Autres points ouverts : voir `STATUS.md`.
