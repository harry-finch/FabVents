---
id: R-049
titre: "Aide à jour et premier lancement guidé"
resume: "Aide réécrite pour les fonctions v1.1–v1.4 et trois bulles discrètes au premier lancement, rejouables depuis l'aide."
statut: specifiee
jalon: v1.5
cree: 2026-12-02
maj: 2026-12-02
livree:
---
## But

Faire découvrir ce que FabVents sait faire depuis la v1.1 : l'aide est datée (ni galerie, ni gravure, ni plaque sans perforation, ni bruit ou canal Forme) et rien n'accompagne le premier lancement.

## Inclus

- Fenêtre d'aide réécrite : prise en main en étapes courtes à jour (galerie, contrôleurs et canaux dont Forme et Bruit, gravure, sans perforation, en situation, export), raccourcis complets (y compris ceux ajoutés par R-042 et R-047 s'ils existent), lien vers la documentation.
- Premier lancement (aucun projet mémorisé sur le poste) : trois bulles discrètes, l'une après l'autre, à passer ou fermer (« Partez d'un motif : Fichier → Galerie », « Posez un contrôleur pour faire varier la taille », « Exportez en DXF ou SVG ») ; jamais remontrées une fois fermées ; rejouables depuis l'aide.
- Respect de `prefers-reduced-motion`, focus géré, textes FR/EN.

## Hors périmètre

- Tutoriels vidéo, documentation utilisateur complète (R-013).

## Dépendances

- R-013 (documentation utilisateur) pour le lien, s'il est livré ; sinon le lien pointe vers le README.

## Critères d'acceptation

- L'aide mentionne la galerie, la gravure, la plaque sans perforation, le bruit et le canal Forme (relecture des clés FR/EN).
- Premier lancement dans un profil vierge : la première bulle s'affiche ; après fermeture et rechargement, elle ne revient pas (test avec stockage local vidé puis rempli).
- Les bulles sont atteignables et fermables au clavier (Échap).
- `npm run check`, `npm test`, `npm run build` sans erreur.

## Vérifications de l'utilisateur

- Relire la nouvelle aide et les trois bulles, et corriger le ton ou le contenu.
