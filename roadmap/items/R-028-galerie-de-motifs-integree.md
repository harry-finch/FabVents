---
id: R-028
titre: "Galerie de motifs intégrée"
resume: "Une douzaine de motifs prêts à l'emploi dans le menu Fichier, adaptés à la plaque en cours, aussi dans la CLI et le MCP."
statut: specifiee
jalon: v1.3
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Montrer d'un coup d'œil ce que FabVents sait faire, et partir d'un motif réussi plutôt que d'une page blanche. Une galerie de motifs intégrée, adaptée à la plaque en cours, complète les gabarits de ventilateur et la bibliothèque personnelle de préréglages. Inspiré du « Template Market » de HoleSnap, sans compte ni nuage.

## Inclus

- **Galerie** dans le menu Fichier : vignettes calculées par le moteur, titre et une ligne de description par motif.
- Une douzaine de motifs, au moins : nid d'abeille (R-017), persiennes (fentes en rangées décalées), grille d'enceinte (R-018), Fibonacci, coquille en spirale logarithmique (R-029), vagues de fentes (R-030), triangles alternés et vannerie (R-019), vagues (R-016), labyrinthe et empreinte (R-021), feuille (R-022), Truchet (R-023), bois (R-026), tourbillon (R-025).
- Choisir un motif l'applique à la plaque en cours, adapté à ses proportions comme les préréglages (EXP-10) : le contour, les éléments de plaque et la fabrication restent inchangés.
- Motifs définis dans `fabvents-core`, pour que la CLI (`fabvents template --list`) et le serveur MCP y aient accès.
- Documentation : ligne EXP dans FEATURES, README (aperçu des motifs), textes FR / EN.

## Hors périmètre

- Partage en ligne ou place de marché (R-011, abandonné).
- Ajout de motifs à la galerie par l'utilisateur : c'est le rôle de la bibliothèque de préréglages.

## Dépendances

- R-016 à R-026, R-029 et R-030 : chaque motif cité attend sa disposition ou son réglage. Un motif dont l'élément serait abandonné est retiré de la liste.

## Critères d'acceptation

- Chaque motif de la galerie, appliqué à une plaque de 200 × 150 mm en 3 mm : aucune erreur, nervure minimale ≥ 1 mm, export STEP accepté (test sur tous les motifs).
- Le même motif appliqué à une plaque ronde de 120 mm reste dans la zone utile (test).
- `fabvents template --list` affiche les motifs de la galerie.
- Les vignettes de la galerie s'affichent en moins d'une seconde à l'ouverture.
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Parcourir la galerie et dire quels motifs garder, retoucher ou ajouter.
