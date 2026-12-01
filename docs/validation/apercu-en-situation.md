# Validation — aperçu en situation sur photo (R-032)

Date : 01/12/2026. Chrome 158 sans fenêtre (rendu logiciel, sans GPU), MacBook M-series, serveur de développement (`npm run dev`).

## Mire

[`ui/test/mire.mjs`](../../ui/test/mire.mjs) écrit `ui/test/mire-situation.png` : photo de 4 000 × 3 000 px d'un mur sur lequel un damier de 600 × 400 mm (cases de 50 mm, cadre noir de 6 mm) est vu en perspective, coins connus (px : bas gauche 1 012,5 × 2 310 ; bas droit 2 987 × 2 105,25 ; haut droit 2 851 × 905 ; haut gauche 1 180,75 × 702).

```bash
cd ui && node test/mire.mjs
```

Projet de contrôle : plaque rectangulaire 600 × 400 mm, coins vifs, marge 8 mm, grille carrée au pas de 50 mm décalée de 25 mm (un trou au centre de chaque case), trous de 30 mm (96 perforations).

## Contrôles

| Critère | Contrôle | Résultat |
| --- | --- | --- |
| Perforations alignées sur un rectangle de la photo | Coins de la plaque posés sur ceux du damier ; vue et export à 4 000 × 3 000 px, recadrés sur le coin le plus fuyant | Chaque trou montre une seule case (aucune limite de case dans un trou), les rangées suivent les bords du damier, le bord de la plaque recouvre le cadre noir au pixel près |
| Photo 4 000 × 3 000 et 2 000 trous sans saccade | Grille hexagonale 600 × 400 mm au pas de 10,5 mm, trous de 7 mm (2 235 perforations), bois clair ; un coin déplacé à chaque image | Rendu de la plaque : 8 ms par image sur un canevas de 1 700 × 1 600 px (écran haute densité) ; dans l'application (1 440 × 900) : une image toutes les 16,7 ms (médiane), 20,6 ms au 95ᵉ centile |
| PNG à la résolution de la photo | Export de la mire | PNG de 4 000 × 3 000 px (environ 0,3 s, 4 Mo) |
| Reprise au lancement | Photo importée, un coin déplacé, rechargement | Photo (4 000 × 3 000) et coin déplacé rendus |
| Perdus à l'ouverture d'un autre projet | Projet d'exemple ouvert, puis rechargement | Plus de photo ni de placement, avant et après rechargement |
| Coins croisés | Deux coins intervertis | Plaque non posée, cadre rouge, message dans la vue, export désactivé |
| Thèmes et largeurs | Captures 1 440 × 900 et 1 100 × 800, sombre et clair | Aucun débordement ; noms des aspects entiers à 1 100 px |

## Reste à voir par l'utilisateur

- Réalisme du rendu sur une vraie photo de mur (claustra) et du rétroéclairage sur un caisson.
- Fluidité sur un écran haute densité avec accélération GPU (les mesures ci-dessus sont en rendu logiciel) et dans l'application de bureau (WebKit).
