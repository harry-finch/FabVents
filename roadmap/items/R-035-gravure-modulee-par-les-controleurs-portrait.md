---
id: R-035
titre: "Gravure modulée par les contrôleurs (portrait guilloché)"
resume: "Les contrôleurs pilotent l'amplitude, l'écart, la phase et le mélange des traits gravés ; une image module l'amplitude pour un portrait façon billet de banque."
statut: specifiee
jalon: v1.4
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Faire ce qu'un tour à guillocher ne fait pas : moduler les traits par les contrôleurs de FabVents. Un point gonfle la vague à un endroit, une ligne fait varier la phase, une image module l'amplitude pour dessiner un **portrait guilloché**, comme sur un billet de banque. C'est ce qui distinguerait FabVents des générateurs de guilloché.

## Inclus

- Chaque calque de gravure peut être piloté par les contrôleurs existants (point, ligne, courbe, cercle, ellipse, polygone, image, et bruit R-015 s'il est livré), selon la règle de mélange actuelle (ADR-0004).
- Les canaux existants y prennent ce sens :
  - **Taille** → amplitude des traits.
  - **Espacement** → écart entre traits.
  - **Angle** → déphasage.
  - **Forme** → mélange entre le générateur du calque et un second générateur choisi : un morphing de traits.
- Le calque choisit, canal par canal, de suivre ou non les contrôleurs. Un même contrôleur peut piloter la perforation et la gravure (synchronisation, FLD-06).
- **Portrait guilloché** : un préréglage applique une image à l'amplitude de vagues serrées, avec un contraste réglé pour un rendu lisible.
- L'écart variable reste ordonné : deux traits voisins ne se croisent jamais. Le moteur le garantit en bornant la variation, et le signale par un avertissement à code stable quand il borne.
- Documentation : lignes ENG dans FEATURES, ADR-0004 et ADR de la gravure complétés, textes FR / EN.

## Hors périmètre

- Modulation par une seconde image en couleur, gravure en niveaux de profondeur.
- Contrôleurs propres à un calque de gravure, invisibles pour la perforation : les contrôleurs restent communs, chaque calque choisit ses canaux.

## Dépendances

- R-033 (couche de gravure). R-034 pour le morphing entre générateurs. R-015 pour le bruit, facultatif.

## Critères d'acceptation

- Vagues d'amplitude de base 0, un point de cible 2 mm et de portée 30 mm : amplitude 2 mm sous le point, 0 au-delà de 30 mm (test).
- Image d'un dégradé noir vers blanc sur l'amplitude : l'amplitude décroît de façon monotone le long du dégradé (test).
- Écart piloté de 0,5 à 3 mm : aucun croisement entre traits voisins (test sur 20 graines de bruit).
- Sans contrôleur, géométrie identique à celle de R-033 et R-034 (non-régression).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Faire un portrait guilloché à partir d'une photo de votre choix et juger sa lisibilité à l'écran.
- Graver ce portrait et juger le rendu réel.
