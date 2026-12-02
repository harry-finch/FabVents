# Catalogue des composants

Chaque composant existe dans FabSpeed et/ou FabVents ; la colonne « Kit » indique s'il est fourni prêt à l'emploi dans `assets/starter/src/`. Icônes : `@lucide/svelte`, tailles indiquées.

| Composant | Kit | Rôle |
| --- | --- | --- |
| Boutons `.btn` (primaire, secondaire, discret, icône) | `app.css` | Actions |
| Champ `.input` | `app.css` | Saisie texte |
| `NumField` | ✓ | Propriété numérique avec unité |
| `Field` | ✓ | Propriété non numérique |
| `Segmented` | ✓ | Choix exclusif court |
| `Section` | ✓ | Section repliable de panneau |
| `Disclosure` | ✓ | « ▸ Avancé » |
| `Popover` | ✓ | Menu déroulant, sélecteur riche |
| `Dialog` | ✓ | Fenêtre modale |
| `Alerts` | ✓ | Messages du moteur |
| `Tag` | ✓ | Étiquette d'état ou d'origine |
| `AppBar` | ✓ (gabarit) | Barre d'application |
| `StatusBar` | ✓ (gabarit) | Barre d'état |
| `tip` (action) | ✓ | Infobulle |
| `Figure` | skill `fab-illustration-system` | Illustration au trait : état vide de l'espace de travail, premier lancement, À propos, aperçu paramétrique d'une fiche |
| Toasts | ✓ (`ui.toast`, `App.svelte`) | Confirmation passagère |
| Barre d'outils, onglets, curseur, barre de lecture, menu contextuel, sélecteur à pictogrammes, liste d'éléments, mesures, cellule de résultat, `kbd`, voile de dépôt | modèles ci-dessous | — |

## Boutons

Trois niveaux, jamais plus :

| Classe | Dessin | Usage |
| --- | --- | --- |
| `.btn.primary` | fond `--accent-strong`, texte `--on-accent` (≥ 4,5:1), survol et menu ouvert `--accent-strong-hover`, enfoncé `--accent-strong-pressed` | **Une** action principale par contexte |
| `.btn` | fond `--bg-elevated`, bord `--border-strong`, survol `--bg-hover`, enfoncé `--bg-pressed` | Actions courantes (Ajouter, Importer…) |
| `.btn.quiet` | transparent, texte secondary, survol `--bg-hover` + primary | Actions de faible poids, icônes de barre |
| `.btn.icon` | carré de 28 px, sans padding ; à combiner avec `quiet` | Fermer, aide, dupliquer, supprimer |

Communs : hauteur 28 px, padding 0 12 px (quiet : 0 8 px), rayon 4 px, `--fs-sm` 500, icône 14 px + texte avec 6 px d'écart, `white-space: nowrap`, désactivé à opacité 0,45. Variante compacte dans une liste : 24 × 24 px.

Une action principale qui attend une donnée est **désactivée** tant que la donnée manque (« Enregistrer le motif » sans nom), avec une infobulle qui dit quoi fournir.

**Cibles** : tout élément interactif de la barre d'application et des panneaux mesure au moins **24 × 24 px** (WCAG 2.5.8) : segments, boutons d'icône, libellés de cases à cocher (`min-height: 24px`, le libellé entier est la cible).

Icône seule ⇒ `aria-label` **et** `use:tip` (avec le raccourci entre parenthèses : « Aide (?) »).

## Champ de saisie `.input`

Hauteur 28 px, fond `--bg-control`, bord `--border-control` (≥ 3:1, survol `--border-control-hover`, focus `--accent`, sans halo), rayon 4 px, padding 0 8 px. Les sélecteurs de panneau (`Popover` déclenché par un bouton `.input`) prennent le même bord. Erreur : bord `--danger` (classe `bad`) + `aria-invalid`. Placeholder en muted.

## `NumField` — propriété numérique

Grille `100px | 1fr | 30px` : libellé (secondary, `--fs-sm`, tronqué), champ aligné à droite en chiffres tabulaires, unité muted.

Comportements (tous obligatoires) :

- saisie dans la langue (virgule en français, espaces ignorés, signe moins `−` accepté), validée à la sortie ou sur Entrée ; Échap rétablit la valeur ; un champ vidé rétablit la valeur ; une saisie illisible est refusée dans le champ avec un message (voir [interactions.md](interactions.md), « Saisie non bridée ») ;
- la valeur entière est sélectionnée au focus ;
- ↑ / ↓ : ± pas (Maj × 10, Alt ÷ 10) ;
- **glisser horizontalement sur le libellé** (curseur `ew-resize`) : 1 pas tous les 4 px, une seule étape d'annulation (`onbegin` / `onend`) ;
- ⓘ (icône `Info` 11 px, muted) à côté du libellé quand un `hint` existe ;
- longueurs reçues et rendues en **mm**, affichées en mm ou en pouces selon `ui.units` ;
- `min` / `max` bornent **les gestes** (flèches, défilement), jamais la saisie : une valeur tapée part telle quelle et le moteur la signale ; `strict` pour un réglage que le moteur ne voit pas (refus dans le champ, avec message) ;
- `invalid` : le moteur signale une erreur sur ce champ (souligné rouge, `aria-invalid`, message en `aria-describedby`) ; le message du moteur cite la valeur telle que le champ l'affiche.

Facultatif, **retour à la valeur proposée** (FabWeave, même geste que le ↺ de la cellule de résultat de FabSpeed) : quand la valeur diffère de la valeur proposée par le modèle ou le moteur (`modified`) et qu'`onreset` est fourni, un ↺ (`RotateCcw` 11 px, muted, survol primary) suit le libellé et ⓘ. Son infobulle et son `aria-label` (`resetHint`) donnent la valeur proposée (« Valeur du modèle : 60 mm ») ; il arrête `pointerdown` pour qu'un clic ne lance pas le défilement du libellé. Avec ⓘ et ↺ dans la colonne, le libellé tient en 14 caractères (voir [typographie.md](typographie.md)).

## `Field` — propriété non numérique

Même colonne de libellé (100 px) ; contrôle dans `1fr` : `Segmented` à deux options, sélecteur, case à cocher, bouton. Case à cocher : `accent-color: var(--accent)`, texte `--fs-sm` secondary à droite, libellé de 24 px de haut au moins.

Bascules **indépendantes** (plusieurs peuvent être actives : « Suivre les contrôleurs » de la gravure FabVents) : des **cases à cocher** natives, en grille de deux colonnes sans rail, jamais des boutons dans un rail — un rail se lit comme un choix unique. La coche dit l'état sans la couleur ; une option sans objet est désactivée et grisée, avec une infobulle qui dit pourquoi.

## `Segmented` — choix exclusif

Rail 28 px (`--segment-track`, bord `--border-control`, padding 1 px, gap 2 px) : segments de **24 px** de haut ; segments égaux (`flex: 1`), rayon 3 px, `--fs-sm` 500 secondary ; segment actif : fond `--bg-elevated`, texte primary, `box-shadow: inset 0 0 0 1px var(--border-strong)` (relief, **pas de bleu**). Rôles `radiogroup` / `radio`, une seule tabulation pour le groupe, ← → (↑ ↓ aussi) déplacent le focus, Entrée ou Espace choisit (`use:roving`), une infobulle par option (`hint`).

2 options → dans un `Field`. 3 options → sous-libellé + pleine largeur. 4 options aux libellés de mots (Aucune / Damier / Rangées / Colonnes) → sous-libellé + **grille 2 × 2** (`grid` : deux colonnes, segments de 24 px) : en ligne, ils se tronquent dans un panneau de 264 px ; 4 options très courtes (chiffres 1–4, ou Rectangle / Disque / Ellipse / Libre qui tiennent mesurés à 1100 px en français et en anglais) peuvent rester en ligne. 5 options ou plus, ou options qui ont besoin d'un pictogramme et d'une description → sélecteur `Popover`. Aucun segment tronqué à 1100 px, dans les deux langues.

Variante de la barre d'application (vue, unités, langue, thème) : rail de 28 px (`--control-h`, padding 1 px, bord `--border-control`), segments de 24 px de haut et 24 px de large au moins (`min-width: 24px`), sans `flex: 1`, segment actif ombré par `--border`, icônes 12 px pour le thème (Monitor, Sun, Moon).

## `Section`, `Disclosure`

Voir [mise-en-page.md](mise-en-page.md). Une section peut être **montrée de l'extérieur** (`reveal`, compteur : ouverte, mémorisée, défilée à l'écran dans son panneau) et, avec `flash`, **mise en évidence** un instant (fond `--bg-selected` et filet intérieur gauche 2 px `--accent`, effacés en 600 ms, sans transition sous `prefers-reduced-motion`) et focalisée sur son titre : « Voir les messages » du menu Exporter. Numéro d'étape : cercle de 16 px, chiffre `--fs-xs` (10,5 px, le minimum de la famille) 600. `Disclosure` : bouton 24 px, chevron 13 px, texte `--fs-sm` muted (survol primary), corps en colonne gap 8 px ; fermé par défaut (`open` pour l'inverse), état mémorisé ; `summary` : résumé d'une valeur non neutre montré replié après le libellé (« : damier, ondulation », `--text-secondary`, ellipse) ; `force` : ouvert d'office tant que la valeur n'est pas neutre ; `hint` : infobulle. Règle : [mise-en-page.md](mise-en-page.md#divulgation-progressive-dans-un-panneau).

## `Popover` — menus et sélecteurs

- Panneau fixe (n'est pas rogné par un panneau qui défile), fond `--bg-elevated`, rayon 6 px, `--shadow-pop`, padding 4 px, largeur fixée (260–320 px), hauteur ≤ 520 px (sauf le sélecteur illustré, ci-dessous).
- S'ouvre sous le déclencheur, au-dessus s'il manque de place ; se ferme au clic extérieur, à Échap (focus rendu au déclencheur), au défilement d'un autre élément, au redimensionnement.
- Déclencheur : bouton avec chevron `ChevronDown` 13 px ; ouvert = fond `--bg-hover` (bouton de barre) ou bord `--accent` (sélecteur dans un panneau).
- **Ligne de menu** : `display: flex; gap: 8px; padding: 6px 8px; rayon 4 px`, icône 14 px secondary, nom primary 500, à droite raccourci (`--fs-xs` muted) ; survol `--bg-hover` ; désactivée à opacité 0,45.
- **Ligne riche** (sélecteur) : pictogramme 22 px, nom 500 + description `--fs-sm` muted sur deux lignes, coche à droite pour l'option courante, ligne courante sur `--bg-selected`.
- Séparateur : 1 px `--divider`, marge 4 px. Sous-titre de groupe : `--fs-xs` 600 majuscules 0,04em `--text-section`, marge `8px 8px 4px`.
- Pastilles d'action rapide (gabarits 40 / 60 / 80…) : 24 px, fond `--bg-control`, bord `--border`, survol bord `--accent`, icône 12 px.
- Note en pied de menu : `--fs-xs` muted (« Ou déposez un fichier dans la fenêtre ») ; avertissement en tête : même taille en `--warning` (« STEP impossible pour l'instant… »).
- **Ligne de contrôle** en tête du menu Exporter (FabVents R-047, règle dans [interactions.md](interactions.md#fichiers)) : grille `14px 1fr`, gap 8 px, padding `6px 8px`, `--fs-sm` ; icône 14 px (`TriangleAlert` `--warning`, `CircleX` `--danger`) ; résumé 500 primary (erreur : `--danger-text` sur `--danger-tint`, rayon 4 px) ; dessous, nombre de messages en muted, « · » et le lien « Voir les messages » (bouton sans fond, `--accent-text`, souligné au survol). Prêt : une ligne `CircleCheck` 13 px `--success` + texte muted. Séparateur sous la ligne. Raccourci d'un format (dernier export, `⌘E`) : à droite de la ligne, `--fs-xs` muted, comme `⌘O` dans le menu Fichier.

### Sélecteur illustré (FabVents R-046)

Pour choisir parmi **plus d'une dizaine d'options qui se reconnaissent mieux à l'image qu'au nom** (dispositions, générateurs de gravure) : `Popover` en mode `side`, déclencheur `.input` inchangé (pictogramme 15 px, nom, chevron).

- Panneau ouvert **à côté** du déclencheur (à droite, sinon à gauche, écart 8 px), **600 px** de large, aussi haut que la fenêtre moins 8 px de chaque côté, remonté pour ne jamais en dépasser le bas, défilement interne au-delà. C'est la seule exception aux 320 × 520 px d'un `Popover`.
- Options **groupées par famille** (sous-titre de groupe comme ci-dessus, 5 groupes au plus), **cartes sur deux colonnes** (écart 2 px) : vignette **64 × 48 px** (fond `--canvas-bg`, bord `--border`, rayon 4 px ; plaque `--plate-fill` en pair-impair, ou traits `--engrave-stroke` de 0,9 px), nom 500 primary, **une description courte** (`--fs-sm` muted, ≤ 52 caractères, deux lignes au plus), padding `5px 6px`. Survol `--bg-hover` ; option courante : fond `--bg-selected`, bord de vignette `--accent`, coche 14 px `--accent-text` en haut à droite. Vignette en calcul : rectangle `--neutral-tint` à la même taille (rien ne bouge à l'arrivée).
- Vignettes **calculées par le moteur** (pas d'image figée), dans le worker, d'avance après le lancement et au plus tard à l'ouverture, gardées pour la session ; moins d'une seconde à froid.
- Clavier : `role="listbox"`, groupes `role="group"`, cartes `role="option"` + `aria-selected` ; `use:roving` avec `spatial` (↑ ↓ vers la carte la plus proche à l'écran) ; à l'ouverture le focus va à l'option courante ; Entrée / Espace choisit et rend le focus au déclencheur ; Échap ferme.
- Mesure : à 1100 × 800, le sélecteur de 16 dispositions tient en un écran (680 px).

### Nom sous une grille de pictogrammes

Une grille de pictogrammes dont certains se ressemblent (formes) porte **sous elle** une ligne `--fs-sm` secondary, marge haute −4 px, qui écrit le nom de l'option choisie (« Feuille ») ; au survol ou au focus d'une tuile, son nom la remplace. Pas d'infobulle sur les tuiles : la ligne la remplace sans masquer la grille. Les tuiles gardent leur `aria-label` ; la ligne est `aria-hidden`.

## Menu contextuel (clic droit sur le canevas)

Même panneau que `Popover` (z-index 600, largeur mini 210 px), lignes de 28 px, icône 14 px dans une colonne de 14 px, `--fs-sm`, désactivé en `--text-disabled`, séparateurs `--divider`. Se ferme sur Échap, clic extérieur, molette ou perte du focus de la fenêtre.

## `Dialog` — fenêtre modale

`<dialog>` natif ouvert par `showModal()` : largeur `min(560–620px, 100vw − 32px)`, fond `--bg-elevated`, rayon 6 px, `--shadow-pop`, voile `--backdrop`. En-tête : titre 14 px + bouton fermer `X` 16 px (quiet icon), padding 12 × 16 px, bord bas. Corps : padding `12px 16px 16px`, `--fs-md`, interligne 1,55, hauteur ≤ 70–78 vh avec défilement. Pied facultatif : actions à droite (Annuler en `btn`, validation en `btn primary`), bord haut. Sous-titres `h3` en petites capitales.

Fenêtre d'édition **sans validation** (les changements s'appliquent en direct, comme l'atelier de formes de FabVents) : pied avec, à gauche, une note `--fs-sm` muted (« Modifications appliquées en direct ; ⌘Z pour revenir ») et, à droite, un bouton `btn` **Fermer** — pas de bouton OK qui laisserait croire à une validation.

Assistant en plusieurs étapes (premier lancement) : points d'avancement 8 px dans l'en-tête (`--border-strong`, fait `--text-muted`, courant `--accent`), corps de 300 px de haut au moins, phrase d'introduction en `--fs-lg`, boutons Précédent / Suivant en pied.

## Bulle de premier lancement

Pour faire découvrir **trois** gestes au plus au premier lancement (FabVents R-049 : galerie, contrôleur, export), sans assistant modal :

- Bulle **non modale** (`role="dialog"`, `aria-labelledby` / `aria-describedby`, sans voile) : rien n'est masqué ni bloqué, l'utilisateur peut travailler bulle ouverte. Elle attend qu'une fenêtre modale (aide, galerie…) soit fermée.
- 280 px, fond `--bg-elevated`, bord 1 px `--border-strong`, rayon 6 px, `--shadow-pop`, padding `8px 12px 12px`, z-index sous les menus (450). **Pointe** de 10 px (carré tourné, même fond et bord) face au centre de l'élément concerné, à 12 px au moins des coins.
- **Ancrée** sous l'élément concerné (au-dessus s'il manque la place), écart 10 px, centrée sur lui puis ramenée dans la fenêtre à 8 px près ; replacée au redimensionnement. Les ancres sont marquées `data-tour="…"` (FabVents : menu Fichier, groupe des outils du canevas, bouton Exporter).
- Contenu : titre `--fs-md` 600 (une consigne : « Partez d'un motif »), une phrase `--fs-sm` secondary interligne 1,45 (≤ 130 caractères, avec le chemin du menu et la touche), en pied « 1 sur 3 » (`--fs-xs` muted) et le bouton `btn` **Suivant** (**Terminer** sur la dernière) ; X 14 px (`btn quiet icon` 24 px) « Fermer la visite » en haut à droite. Pas de bouton bleu : l'action principale de l'écran reste Exporter.
- Clavier : à l'apparition, le focus va à « Suivant » (sans défilement) ; Échap ou X ferment la visite, le focus revient où il était. Fermée ou terminée, elle **ne revient plus** d'elle-même ; « Revoir la visite guidée » dans l'aide la rejoue.
- Apparition : 1,2 s après le premier dessin, fondu et montée de 4 px en 160 ms, **sans animation** sous `prefers-reduced-motion: reduce`.

## `Alerts` / liste de messages

- Erreur bloquante : ligne `CircleX` 14 px rouge sur fond `--danger-tint`, texte `--danger-text`.
- Avertissement : `TriangleAlert` 14 px orange, texte primary, **sans fond**.
- Information : `Info` 13–14 px cyan, texte secondary ; **repliées** derrière « ▸ ⓘ 3 remarques — aperçu de la première… ».
- Lignes : padding 5 × 8 px, `--fs-sm`, interligne 1,45, icône alignée sur la première ligne (`margin-top: 1px`). `aria-live="polite"`.
- Variante compacte (inspecteur FabVents) : grille `14px 1fr`, gap 6 px, sans fond pour les erreurs mais texte `--danger-text`.

## `Tag` — étiquette

Icône 11 px + texte `--fs-xs` 600, padding 1 × 5 px, rayon 3 px, couleur de sens sur sa teinte. Passe en icône seule quand la place manque (requête de conteneur `@container (max-width: 290px)`), le texte restant dans l'infobulle. Exemples FabSpeed : Testé (`FlaskConical`, cyan), Validé (`ShieldCheck`, vert), Calculé (`Calculator`, gris), Modifié (`Pencil`, violet), Dérivé (`GitBranch`, orange).

## Barre d'outils de l'espace de travail

- Bouton d'outil : 30 × 28 px, transparent, icône 16 px secondary ; survol `--bg-hover` ; **actif : fond `--bg-selected`, icône `--accent-text`** ; désactivé opacité 0,35. Groupe radio, 2 px d'écart.
- Infobulle d'outil sur deux lignes : « Nom (raccourci) » puis une phrase d'usage.
- **Onglets** : texte `--fs-md` 500 muted, 10 px d'écart, pleine hauteur de la barre ; actif : texte primary + **soulignement 2 px `--accent`**. **Toujours tous affichés, dans l'ordre de leurs raccourcis** (`1` à `9`) : un onglet sans objet pour le contexte (disposition, mode) reste à sa place, en `--text-disabled`, non activable (`aria-disabled`, pas `disabled`, pour garder l'infobulle et le focus) ; son infobulle dit pourquoi, et sa touche affiche ce message au lieu de ne rien faire. Pas de chiffre à côté du nom (il se lit comme le numéro de l'onglet) : un **point** de 5 px en exposant, couleur du texte à 75 %, hors du flux (la largeur de l'onglet ne change pas), signale un onglet qui a des éléments. Infobulle sur trois lignes : « Nom (raccourci) », l'effet (ou la raison d'un onglet sans objet), le nombre d'éléments (« 2 contrôleurs »). FabVents R-044 : `ui/src/lib/tabs.ts`.
- **Nom d'un onglet** : un onglet de l'espace de travail ne porte pas le nom d'une section du panneau, sauf s'il en est le prolongement et les lie dans les deux sens (choisir l'onglet ouvre la section, même repliée, et la fait défiler à l'écran ; la section a un bouton « Voir sur le canevas »). FabVents : « Plaque » → **Fixations**, « Forme » → **Morphing** ; **Gravure** ↔ section ⑥ Gravure.
- Zoom : pourcentage tabulaire centré dans 48 px (100 % = taille réelle à l'écran, 96 px par pouce CSS).

## Curseur (`input type="range"`)

Curseur natif (FabSpeed, réglage du pas latéral ; FabWeave, avancement de l'impression) : `flex: 1; min-width: 0; accent-color: var(--accent)`, accompagné de sa valeur (champ ou lecture tabulaire). Clavier natif : flèches, Origine, Fin. Vertical (coupe en Z de FabWeave) : `writing-mode: vertical-lr; direction: rtl` (le bas = la valeur basse), dans un panneau de 44 px de large, valeur en haut, unité en bas, `--fs-xs`.

**Barre de lecture** d'une vue (FabWeave, avancement) : panneau flottant en bas de la vue, pleine largeur à `--s2` des bords, fond `--bg-panel`, bord `--border`, rayon 4 px ; bouton lecture / pause (`Play` / `Pause` 15 px, `btn quiet icon`), curseur, lecture tabulaire `--fs-xs` secondary à droite (« 62 % · 3 h 12 min / 7 h 27 min · Z 48,2 mm »). La légende de la vue remonte au-dessus de la barre.

## Liste d'éléments (inspecteur)

Lignes de 26 px, padding 0 4 px, rayon 4 px : icône du type, nom (secondary → primary au survol), valeur courte à droite en muted (`Ø 4,3 mm`). Sélection : `--bg-selected`. En dessous, boutons d'ajout `btn` avec icône (« + Trou de fixation », « ▢ Zone rectangulaire »).

## Mesures (`dl`)

Grille `1fr auto`, gap 6 × 8 px : terme `--fs-sm` secondary, valeur à droite tabulaire ; la mesure clé en `--fs-lg` 600 ; une mesure hors tolérance en `--warning` (avec infobulle qui dit pourquoi). Une mesure qui n'a pas de sens pour le contexte est retirée ou remplacée par celle qui en a, jamais affichée « pour la forme » (FabVents R-045 : pas de « Taille » pour un labyrinthe, « Largeur fente » pour des tuiles de Truchet). L'action liée aux mesures (« Viser un taux ») est une icône de l'en-tête de la section, pour que le bloc fixé reste court.

## Puces « Agir aussi sur »

Pour ajouter en un clic un aspect que l'objet sélectionné n'a pas encore (FabVents R-048 : canaux d'un contrôleur) : une ligne libellé `--fs-sm` secondary, puis des puces `+ Nom` de 22 px (padding 0 8 × 0 6 px, rayon 11 px, fond `--bg-control`, bord `--border-control`, texte `--fs-sm` secondary ; survol : bord `--border-control-hover`, texte primary), écart `--s1`, retour à la ligne permis. Une puce sans objet pour le contexte reste à sa place, atténuée (`--text-disabled`, bord `--border`, sans fond), `aria-disabled`, sa raison en infobulle (la même que l'onglet correspondant). Chaque aspect actif a sa section, retirée par un `X` dans son en-tête (« Retirer de ce canal ») ; ajouter et retirer sont chacun une étape d'annulation, sans confirmation ; le focus va à la section ajoutée, ou à la puce revenue.

## Nom d'un objet modifiable sur place

Dans l'en-tête de l'inspecteur : icône du type + champ sans cadre au repos, 600 primary, le nom par défaut (« Point 1 ») en texte de substitution de même couleur ; cadre `--border-control` au survol, `--accent` et fond `--bg-control` au focus ; Entrée valide, Échap rend le nom enregistré ; vide = nom par défaut (rien d'écrit dans le fichier). Le nom remplace « Type n » dans les listes et sur le canevas.

## Cellule de résultat (FabSpeed)

Bloc sans cadre, séparé de ses voisins par un trait vertical `--divider`, padding 8 × 12 px : en tête libellé en petites capitales + ⓘ + actions mini (20 px, copie visible au survol seulement) + `Tag` d'origine ; puis le chiffre en 28 px 600 avec son unité en `--fs-md` secondary ; puis une ligne secondaire `--fs-sm` muted. Cliquer le chiffre le rend modifiable ; une valeur saisie prend la couleur « utilisateur » et un bouton ↺ pour revenir à la proposition. Aperçu d'une variante (survol d'un levier) en `--success`.

## Encart du document (barre d'application)

`label.pbox` de 28 px : fond `--bg-panel`, bord `--border-control` (survol `--border-control-hover`, focus `--accent`), icône `FileText` 14 px, libellé « Projet » `--fs-sm` secondary, nom en **600 primary** modifiable sur place. Sans nom, l'encart montre « Projet sans nom » seul : le libellé « Projet » passe en `sr-only` (pas de mot répété). **La largeur suit le texte** (texte invisible `.sizer` et `input` dans la même case de grille), 460 px au plus (280 px sous 1100 px). FabSpeed y montre la machine active.

## Toasts

En bas au centre (36 px au-dessus du bas), fond `--tooltip-bg`, texte `--tooltip-text` `--fs-sm`, padding 8 × 14 px, rayon 6 px, `--shadow-pop`, apparition `rise` 160 ms (6 px vers le haut), 2,6 s, `pointer-events: none`, `aria-live="polite"`.

## Infobulle (`use:tip`)

Bulle unique partagée, fixe, max 280 px, padding 6 × 8 px, rayon 4 px, `--tooltip-bg` / `--tooltip-text`, 500 11,5 px, `white-space: pre-line` (retour à la ligne par `\n`). Délai **380 ms** au survol ou au focus clavier, fondu 120 ms, sous l'élément (au-dessus s'il manque de place), masquée au clic. Fournit aussi l'`aria-label` d'un bouton sans texte.

## `kbd`

`display: inline-block; padding: 1px 6px; bord --border-strong; rayon 4 px; fond --bg-control; 500 --fs-sm`. Tableau des raccourcis de l'aide : grille `120–150px 1fr`.

## Voile de dépôt

Pendant un glisser de fichier au-dessus de la fenêtre : couche fixe plein écran (z 800), fond `--backdrop`, **bord pointillé 2 px `--accent`**, une phrase `--fs-lg` au centre qui dit ce qu'on peut déposer (« Déposer un projet FabVents (.json, .svg) ou une image (contrôleur Image) »).

## Barre d'état

Pastille 7 px (vert prêt, orange chargement, rouge hors service) + texte ; séparateurs 1 × 12 px `--border-strong` ; à gauche état, version, compteurs, **la donnée clé du résultat** (FabVents : « 32,8 % · nervure 1,04 mm », en `--text-secondary`), durée du calcul ; à droite contexte (curseur, machine) ; un état transitoire important en `--warning` (« calcul au relâchement ») ; une donnée clé hors tolérance en `--warning` **avec** l'icône `TriangleAlert` 12 px (jamais la couleur seule), la raison en infobulle et en texte pour les lecteurs d'écran.

## Pictogrammes maison

Quand Lucide n'a pas l'icône (formes de perforation, dispositions, opérations d'usinage, fraises) : SVG 24 × 24, `fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"`, couleur héritée du texte, taille passée en propriété. Ils doivent se confondre avec Lucide.

## Motifs complémentaires

Pour les lignes de tâche, tableaux filtrables, encarts de source ou de proposition et interfaces d’assistance, utiliser les spécifications de [beautiful-ui.md](beautiful-ui.md). Le kit fournit TaskList, RecordsTable, ContextCard, ProposalCard et AssistantPanel ; les autres motifs sont à implémenter selon le besoin.
