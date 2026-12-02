# État du projet

**Jalon** : **v1.1 — contrôleurs et réseaux**, **v1.2 — générateurs organiques**, **v1.3 — raffinements et galerie** et **v1.4 — gravure et guilloché** développées (30/11 et 01/12/2026), et **v1.5 — ergonomie** (02/12/2026, issue de l'audit UX), à tester (actions dans FabBoard) ; publiées en **version 1.1.0** (tag `v1.1.0`, release GitHub), voir [ROADMAP.md](ROADMAP.md). v1.0 (publication, R-008) : release `v1.0.0` publiée sur GitHub, installeurs à vérifier. v0.1 à v0.6 validées, v0.7 livrée pour essai.

| Élément | État |
| --- | --- |
| Contours | Rectangle arrondi, disque, ellipse, contour libre importé (SVG, DXF) ou tracé (courbe fermée → « Utiliser comme contour ») ; contours intérieurs importés en trous découpés |
| Zone perforée | Plaque entière, disque ou rectangle arrondi, réduite de la marge |
| Bords | Par le centre, trous entiers, **découper** (booléens `i_overlay`) ; fusion des trous qui se chevauchent ; îlots comptés et signalés |
| Éléments de plaque | Onglet Plaque (touche `5`) : trous de fixation (découpés) et zones réservées (disque, rectangle, tracé), garde réglable ; signalés s'ils débordent de la plaque |
| Gabarits | Grilles de ventilateur 40 / 60 / 80 / 92 / 120 / 140 mm (menu Fichier) |
| Mesures | Taux d'ouverture exact (chevauchements, découpe, îlots) |
| Exports | SVG, DXF R12, projet, PNG 300 dpi, **STEP** AP214 (B-Rep explicite : cylindres, cônes en dépouille), **STEP par dalle** (ZIP) ; découpes en arcs exacts dans tous les exports |
| Export STEP | Fabrication → Export STEP : dépouille (± 45°), dalles colonnes × rangées (1 à 20) ; perforations en cause en rouge, coupes des dalles en pointillés ; export refusé avec la raison si la dépouille ferme ou perce une paroi, si une coupe traverse une paroi en dépouille, si un trou de fixation déborde |
| Dispositions v0.5 | **Voronoï** (taille des cellules, nervure, congé, relaxation de Lloyd pondérée, tirage) ; **lignes fluides** (écart, largeur, direction, bouts ronds ou plats) ; canaux Taille, Espacement et Angle repris (nervure / largeur, densité / écart, direction) |
| Formes v0.6 | **Forme dessinée** (atelier : calques union / soustraction, primitives cotées, nœuds, Bézier, congés, symétries miroir et radiale, réponse au canal Taille, pivot, import SVG / DXF) ; **canal Forme** (touche 6) : morphing vers une forme cible simple ou dessinée |
| Automatisation v0.7 | **Viser un taux d'ouverture** (Mesures : taille ou espacement, nervure mini respectée, meilleur réglage signalé) ; **préréglages** (Fichier : bibliothèque du poste, import / export, adaptés à la plaque en cours) ; disposition **Script** (Rhai, curseurs déclarés par le script) ; binaire **`fabvents`** (info, export, solve, template, serveur **MCP**) ; **application de bureau** Tauri (fenêtres natives, enregistrement sur place, fichiers récents) |
| Motifs v1.1 | Contrôleur **Bruit** (Perlin, octaves, graine) et **dispersion** trou par trou ; **répétition** des contrôleurs (bandes, vagues, ondes) ; **alternance** de grille (damier, rangées, colonnes ; triangles pavés) ; dispositions **Maillage** (nid d'abeille à nervure réglée, contours exacts) et **Rayons** (réseau polaire, doublement, torsion) ; formes **anneau à ponts, losange, croix, chevron, ellipse, feuille** (arcs exacts) ; **spirale logarithmique**, **anneaux polygonaux**, **grille ondulée** ; **pas lié à la taille** (proportionnel ou écart constant) |
| Générateurs v1.2 | **Labyrinthe de Turing** (Gray-Scott, préréglages labyrinthe / empreinte / taches / bandes, rayures orientées par le canal Angle, taux visé sans resimuler) ; **nervures de feuille** (colonisation de l'espace, sans îlot) ; **Truchet** (arcs exacts ou diagonales, orientation par graine ou par image) ; **le long du contour** (rangées parallèles au contour, contournement des éléments de plaque) ; barre d'outils du canevas compactée selon la place |
| Raffinements v1.3 | Lignes fluides : **turbulence, ondulation, tourbillon**, semis complet ; **Voronoï étiré** ; image : **niveaux, gamma, seuil, contours** ; **aperçu en situation** (photo, perspective, matière, rétroéclairage, export PNG) ; **galerie** de 15 motifs (Fichier, CLI `template --list`, MCP) |
| Gravure v1.4 | **Couche de gravure** (calques, masque zone / cadran / tracé, évitement des perforations, ordre des traits, temps estimé ; DXF `ENGRAVE` et SVG `engrave` avant les découpes, export gravure seule) ; **générateurs guillochés** (rosette, grain d'orge, moiré, rose des vents, soleil, spirales, spirographe, clous de Paris, vagues ; 20 préréglages, tirage au hasard) ; **gravure modulée** par les contrôleurs (portrait guilloché) ; **perforations le long des courbes** guillochées (Chemin) ; plaque **sans perforation** (gravure seule) ; **vagues distordues** et **Truchet gravé** (bord fermé) |
| Ergonomie v1.5 | Contrastes AA et cibles de 24 px ; saisie non bridée ; clavier (une tabulation par groupe, F6 entre zones, lien d'évitement, messages annoncés) ; panneau Motif replié avec résumés (1 076 px au lieu de 1 599) ; onglets Fixations et Morphing, stables et liés aux sections ; mesures fixées et taux dans la barre d'état ; inspecteur de contrôleur épuré et contrôleurs nommés ; sélecteurs illustrés par le moteur ; contrôle avant export et ⌘E ; aide réécrite et premier lancement guidé |
| Fichiers | Format de projet v6 ; v1 à v5 se lisent tels quels (empreintes de géométrie de la v1.0 figées par test) |
| Tests | `cargo test --workspace` : 422 tests verts ; `npm test` : 100 ; clippy : 0 avertissement ; `npm run check` : 0 erreur ; `npm run build` |
| Vérifié | Navigateur : solveur (30 % hors d'atteinte → 25,9 % au mieux, nervure 1 mm), préréglage enregistré puis appliqué à une plaque 240 × 120 (pas × √2), script d'exemple et ses trois curseurs, exports toujours téléchargés. CLI : gabarit, solveur, exports SVG / STEP / PNG, session MCP réelle sur stdio. FreeCAD : STEP des jalons précédents |
| Non vérifié | STEP dans Fusion 360, PrusaSlicer, SolidWorks ; DXF réels importés ; exports relus dans LightBurn ; découpe et impression d'une pièce |

## Points ouverts

- Fibonacci : l'espacement ne varie qu'avec la distance au centre.
- Motifs où tout se chevauche : la mesure des paires et l'union dominent le calcul.
- Contour libre : la distance au bord parcourt toutes les arêtes (lent au-delà de quelques milliers de sommets).
- Importer un contour garde les éléments de plaque existants (ceux d'un gabarit peuvent alors déborder : signalé, et l'export STEP est refusé).
- Le taux d'ouverture est mesuré sur les polygones fins des découpes : jusqu'à 0,1 % d'écart avec le volume exact du STEP sur les motifs très fusionnés.
- Dépouille et dalles ensemble : seulement si toutes les coupes trouvent un intervalle libre entre les perforations.
- Voronoï : la relaxation de Lloyd atténue les variations de densité (deux fois plus de cellules près d'un contrôleur qui divise l'espacement par deux, au lieu de quatre) ; bord en escalier hors plaque rectangulaire sans le mode Découper.
- Lignes fluides : avec le semis complet (par défaut pour une nouvelle disposition depuis la v1.3), les zones vides se comblent ; les anciens projets gardent le semis sur la transverse, où une zone qu'elle ne traverse pas reste vide ; bouts ronds facettisés dans le STEP.
- Formes dessinées et formes intermédiaires du morphing : polygones facettisés à 0,004 mm (pas d'arcs dans le DXF ni le STEP) ; îlots et pièces détachées écartés (signalé) ; une cible simple prend ses paramètres par défaut.
- Atelier : pas d'outil plume à main levée (ajout de nœuds par double-clic sur un bord).
- Application de bureau non signée (macOS : clic droit → Ouvrir au premier lancement) ; CLI Tauri épinglée en 2.11.5 (Rust 1.88).
- Moteur WebAssembly de 2,8 Mo (880 Ko compressé) depuis l'ajout de Rhai.

## À suivre

Actions en attente dans FabBoard : vérifications de la v1.1 (R-015 à R-020, R-029 à R-031), de la v1.2 (R-021 à R-024), de la v1.3 (R-025 à R-028, R-032), de la v1.4 (R-033 à R-036, R-038, R-050 à R-052), de la v1.5 (R-039 à R-049), de la v1.0 (R-008) et de la v0.7. Release `v1.1.0` : installeurs Windows et Linux construits par le workflow, `.dmg` macOS construit en local et joint à la main ; idée R-037 (rubans découpés le long des courbes guillochées), voir [ROADMAP.md](ROADMAP.md).
