---
id: R-027
titre: "Image : gamma, seuil, niveaux et contours"
resume: "Réglages de l'image pour des logos lisibles, et mode Contours où la force des bords pilote un canal."
statut: specifiee
jalon: v1.3
cree: 2026-11-30
maj: 2026-11-30
livree:
---
## But

Rendre un logo ou une photo plus lisible en perforations. Aujourd'hui l'image ne passe que par sa luminance et un contraste ; les contours d'un logo se perdent dans le demi-ton. Inspiré des réglages de HoleSnap Pattern (gamma, seuil, accentuation des contours).

## Inclus

- Nouveaux réglages du contrôleur Image : **gamma**, **seuil** (0 : désactivé, sinon deux niveaux seulement), **niveaux** (noir et blanc de référence, pour étaler une image terne).
- Mode **Contours** : le poids vient de la force des contours de l'image (gradient après un léger flou), et non de sa luminance, avec une épaisseur réglable (mm). Il s'applique à n'importe quel canal. Par exemple, sur le canal Forme, les trous changent de forme le long du contour d'un logo.
- Aperçu de l'image traitée (après gamma, seuil, niveaux ou contours) quand le contrôleur est sélectionné.
- Projet : champs optionnels de l'influence ; une image existante se rend à l'identique.
- Documentation : FEATURES (FLD-10) et ADR-0006 complétés, exemple « logo dont le contour change de forme » dans la documentation, textes FR / EN.

## Hors périmètre

- Vectorisation d'une image en contours de découpe.
- Couleur : l'image reste en niveaux de gris.
- Tramage par diffusion d'erreur (Floyd-Steinberg) : idée à part.

## Dépendances

Aucune.

## Critères d'acceptation

- Gamma 1, seuil 0, niveaux 0 et 255 : géométrie identique à la v1.0 (non-régression).
- Seuil 128 : deux valeurs de canal seulement sur la plaque (test).
- Mode Contours sur un disque noir sur fond blanc : poids maximal sur le cercle, nul au centre et loin du disque (test).
- Les contrôles du projet passent.

## Vérifications de l'utilisateur

- Importer un logo de l'utilisateur, l'accentuer par le mode Contours et juger la lisibilité.
