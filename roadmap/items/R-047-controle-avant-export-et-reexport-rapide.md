---
id: R-047
titre: "Contrôle avant export et réexport rapide"
resume: "Le menu Exporter rappelle les avertissements (îlots, nervures fines) et ⌘E réexporte le dernier format."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Éviter de partir à l'atelier avec une pièce défectueuse : aujourd'hui, le menu Exporter se bloque sur une erreur mais ne rappelle pas les avertissements (12 îlots qui tomberont à la découpe, nervures trop fines). Et réexporter après une retouche demande trois clics à chaque fois.

## Inclus

- Ligne de contrôle en tête du menu Exporter, quand il y a des avertissements : icône, nombre et résumé du plus grave (« ⚠ 12 îlots tomberont à la découpe »), avec un lien « Voir les messages » qui ouvre et met en évidence la section Messages. Aucun avertissement : une ligne « ✓ Prêt à découper » discrète.
- L'export reste possible malgré les avertissements (ce ne sont pas des erreurs) ; les erreurs gardent le blocage actuel.
- Réexport rapide : `⌘E` réexporte le dernier format utilisé (dans le même dossier sur le bureau, nouveau téléchargement dans le navigateur) ; le menu indique le dernier format et son raccourci.
- « Projet FabVents » retiré du menu Exporter : il reste dans Fichier → Enregistrer le projet (décision de l'utilisateur).

## Hors périmètre

- Rapport de contrôle détaillé exporté en PDF.

## Dépendances

Aucune.

## Critères d'acceptation

- Sur le projet Turing par défaut (îlots), le menu Exporter affiche la ligne d'avertissement avec le bon nombre (test DOM).
- `⌘E` après un export SVG réexporte un SVG sans ouvrir le menu (test du gestionnaire de raccourcis) ; sans export précédent, `⌘E` ouvre le menu.
- `⌘E` ne se déclenche pas pendant la saisie dans un champ.
- `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Exporter une plaque avec des avertissements, puis retoucher et réexporter avec ⌘E ; dire si le rappel est utile sans être gênant.
