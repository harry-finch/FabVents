# Interactions et comportements

## Clavier

Raccourcis de la famille (à reprendre tels quels quand la fonction existe) :

| Touche | Action |
| --- | --- |
| `?` | Aide |
| `Échap` | Fermer le menu / la fenêtre ; sinon revenir à l'outil Sélection ; sinon désélectionner |
| `⌘Z` / `⇧⌘Z` (`Ctrl+Y`) | Annuler / rétablir |
| `⌘O` / `⌘S` | Ouvrir / enregistrer le projet |
| `⌘E` | Réexporter le dernier format (sans export précédent, ou format indisponible : ouvrir le menu Exporter) |
| `V` `H` | Outil Sélection / Main |
| Lettre initiale | Autres outils (FabVents : `P` point, `L` ligne, `C` courbe, `R` règle, `I` image) |
| `1` – `9` | Onglets de l'espace de travail, dans l'ordre affiché (stable : un onglet sans objet reste à sa place ; sa touche dit pourquoi) |
| `F` | Cadrer le travail |
| `Espace` maintenu | Déplacer la vue |
| `⌫` / `Suppr` | Supprimer la sélection |
| `← ↑ → ↓` | Déplacer la sélection de 1 mm (Maj : 10 mm) |
| `F6` / `⇧F6` | Zone suivante / précédente (barre d'application, panneau de gauche, barre d'outils, canevas, inspecteur) |
| `Tab` / `⇧Tab` dans le canevas | Élément suivant / précédent de l'onglet affiché ; après le dernier, le focus sort |

Règles :

- Les raccourcis d'une touche sont ignorés quand le focus est dans un champ (`INPUT`, `TEXTAREA`, `SELECT`, `contenteditable`) et quand une fenêtre est ouverte ; `⌘E` aussi (dans un champ, la saisie passe avant).
- `⌘` sur macOS, `Ctrl` ailleurs (`e.metaKey || e.ctrlKey`) ; l'aide affiche `⌘`.
- Chaque raccourci figure dans l'infobulle de son bouton (« Cadrer (F) ») et dans le tableau de l'aide.
- Tous les contrôles sont atteignables à la tabulation ; focus visible : contour 2 px `--accent`, décalage 1 px (`:focus-visible`), jamais supprimé.
- **Groupes à une seule tabulation** (« roving tabindex ») : segmentés, grilles de pictogrammes (formes), nuanciers, listes d'éléments (calques), outils, onglets, sélecteurs de la barre d'application. Tab entre sur l'option choisie ; les flèches déplacent le focus (← → en boucle ; ↑ ↓ d'une rangée dans une grille, comme ← → sur une seule rangée ; Début / Fin), **sans choisir** ; Entrée ou Espace choisit. Une liste dont chaque ligne a une action secondaire (œil d'un calque) est une grille de deux colonnes : ↑ ↓ entre les lignes, ← → vers l'action. Action Svelte `use:roving` (FabVents : `ui/src/lib/roving.ts`, logique pure `nextIndex` testée). Options en groupes de tailles différentes (sélecteur illustré) : option `spatial`, ↑ ↓ vers la rangée voisine à l'écran et l'option la plus proche en colonne, ← → dans l'ordre de lecture (`spatialIndex`).
- **Zones** : chaque zone porte `data-zone` ; F6 / ⇧F6 les parcourt dans l'ordre de l'écran et revient au dernier élément focalisé de la zone. Sans zone focalisée (au chargement), F6 va à l'espace de travail (canevas), ⇧F6 à l'inspecteur : l'inspecteur est atteint en deux appuis au plus.
- **Lien d'évitement** « Aller au canevas » : premier arrêt de tabulation, hors écran tant qu'il n'a pas le focus, puis en haut à gauche (fond `--bg-elevated`, bord `--border-strong`, ombre `--shadow-pop`).
- **Repères** : l'espace de travail (barre d'outils et canevas) est le `main` ; panneaux en `aside` nommés (`aria-label`) ; titres de section en `h2` (le bouton qui replie est dans le titre, apparence inchangée) ; le nom de l'application en `h1`.
- **Canevas** focalisable (`tabindex="0"`) : contour de focus intérieur (`outline-offset: -2px`), jamais au clic ; les flèches déplacent la sélection.
- **Messages du moteur annoncés** : deux régions `aria-live` toujours présentes dans l'inspecteur (`polite` ; `assertive` / `role="alert"` pour une erreur qui empêche le calcul) ; seuls les messages nouveaux sont annoncés, pas ceux déjà là au chargement ; « Plus aucun message » quand tout est corrigé. Un champ en erreur porte `aria-invalid` et son message en `aria-describedby`.
- Un contour de focus contre le bord d'un panneau défilant est intérieur (`outline-offset: -2px`), sinon il est rogné.

## Champs numériques

Voir `NumField` dans [composants.md](composants.md) : langue, Entrée / Échap, flèches (Maj × 10, Alt ÷ 10), défilement par le libellé, sélection au focus. La même grammaire s'applique partout où l'on modifie un nombre (cellule de résultat, cote sur le canevas).

**Saisie non bridée** (règle « rien n'est corrigé en silence ») :

- Une valeur **tapée** part telle quelle vers le moteur, même hors des bornes du champ : taper −20 dans une largeur affiche −20, le moteur la refuse (code stable), le champ est souligné en rouge et le message cite la valeur tapée dans l'unité affichée (« Largeur de la plaque : −20 mm n'est pas accepté, la valeur doit être supérieure à 0. »). Jamais de retour silencieux au minimum.
- Les **gestes de réglage** (flèches, molette, défilement du libellé) restent dans `min` / `max` : une flèche au-dessous du minimum s'arrête au minimum.
- Refusé **dans le champ**, avec un message sous la valeur (`--danger-text`, `--fs-xs`, `role="alert"`) et sans rien changer au document : un texte qui n'est pas un nombre ; un entier que le moteur ne peut pas représenter (compte négatif) ; une valeur hors bornes d'un réglage que le moteur ne contrôle pas (option `strict`, ex. intensité d'un aperçu). La valeur suivante, une annulation ou Échap effacent le refus.
- Champ entier : une saisie non entière est arrondie et l'arrondi est affiché dans le champ.
- Une borne d'interface a toujours son équivalent dans le moteur (même domaine, code stable) ou n'est qu'une borne de geste (plage commode des flèches, la saisie va au-delà) ; on les recense quand on en ajoute.

## Annuler / rétablir

- Toute modification du document passe par une seule fonction (`store.edit(fn, mergeKey?)`) qui empile un instantané.
- Les modifications successives d'**un même champ** (même `mergeKey`, ex. `plate.margin`) fusionnent en une seule étape : taper « 125 » ne crée pas trois étapes.
- Un geste continu (glisser une poignée, défiler un libellé) est encadré par `begin()` / `end()` : une étape pour tout le geste.
- Les réglages d'affichage (zoom, thème, langue, unités, onglet) ne sont **pas** dans l'historique.

## Calcul en direct

- Le document est envoyé au moteur à chaque changement (effet Svelte sur `JSON.stringify(document)`).
- Moteur dans un **Web Worker** (WebAssembly) ou un service local : l'interface ne se fige jamais.
- **Un seul calcul en cours** ; s'il arrive des changements entre-temps, seul le dernier est envoyé ensuite.
- Le moteur garde en cache les étages dont l'entrée n'a pas changé.
- Calcul lent pendant un geste (premier calcul du geste > 60 ms) : les suivants attendent le relâchement ; la barre d'état affiche « calcul au relâchement » en orange.
- Erreur bloquante : pas de résultat, l'ancien résultat n'est pas montré comme valide, l'export est désactivé avec la raison en tête du menu.

## Persistance

| Quoi | Où | Quand |
| --- | --- | --- |
| Document en cours | `localStorage` `<app>.project.v<n>` | 400 ms après le dernier changement ; repris au lancement |
| Thème | `<app>.theme.v1` | au choix ; appliqué **avant le premier affichage** par un script dans `index.html` (pas de flash) |
| Langue | `<app>.locale.v1` | au choix ; sinon langue du navigateur (`en*` → anglais, sinon français) ; `lang` de `<html>` mis à jour |
| Unités, onglet, options d'affichage | `<app>.units.v1` (kit) ou un objet `<app>.prefs.v1` (FabVents) | au choix |
| Sections, divulgations | `<app>.section.<id>`, `<app>.disclosure.<id>` | à l'ouverture / fermeture |

Toujours dans un `try { … } catch {}` : le stockage peut être indisponible (navigation privée) et l'application doit fonctionner sans. Les clés sont versionnées (`.v1`) : changer de format = changer de clé ou migrer.

## Fichiers

- **Ouvrir** : `⌘O`, menu Fichier, ou **glisser-déposer n'importe où** dans la fenêtre (voile pointillé bleu). Le type est reconnu par le contenu, pas seulement par l'extension ; un fichier étranger utilisable (SVG ou DXF quelconque, image) est importé dans le bon rôle plutôt que refusé.
- **Exporter** : menu de l'action principale, une ligne par format avec une description d'une ligne (« DXF R12, calques de découpe intérieure et extérieure, en mm »). Le nom du fichier vient du nom du projet (minuscules, tirets). Le menu Exporter ne contient que des formats de fabrication ou de présentation : le fichier de projet s'enregistre par Fichier → Enregistrer (`⌘S`).
- **Contrôle avant export** (FabVents R-047) : la première ligne du menu Exporter rappelle l'état de la pièce. Des avertissements : icône `TriangleAlert`, résumé du plus grave pour la pièce (ce qui tombe ou perce à la découpe avant ce qui risque de casser ; « 20 îlots tomberont à la découpe »), nombre d'avertissements et lien « Voir les messages » qui ferme le menu, ouvre, fait défiler, met en évidence un instant et focalise la section des messages ; **l'export reste possible** (un avertissement n'est pas une erreur). Aucun avertissement : « ✓ Prêt à découper » discret (`--fs-sm` muted, coche `--success`). Une erreur : les formats sont désactivés et la ligne cite la première erreur sur fond `--danger-tint`. Les informations ne comptent pas.
- **Réexport rapide** : `⌘E` refait le dernier export (format mémorisé par poste) : sur le bureau dans le même dossier, sans fenêtre (fenêtre d'enregistrement si le dossier n'est plus accessible) ; dans le navigateur, un nouveau téléchargement ; le toast donne le fichier. Le menu marque la ligne du dernier format de son raccourci (`⌘E` à droite, `aria-keyshortcuts`) ; l'infobulle du bouton Exporter le rappelle. Ouvert par `⌘E`, le menu met le focus sur le premier format exportable.
- Le projet est embarquable dans l'export quand c'est possible (FabVents : projet dans les métadonnées du SVG, rouvrable).
- Format de projet `{ format: "<app>.project", version: n, … }`, lisible par les versions suivantes.
- Une erreur de lecture donne un message clair en toast, par code stable (« forme.json : ce n’est pas un projet FabVents. », « … : projet créé par une version plus récente de FabVents. »), jamais une exception brute.

## Sélection et manipulation (espaces de travail graphiques)

- Clic : sélectionner ; clic dans le vide : désélectionner ; l'inspecteur suit.
- Survol d'un objet : contour plus visible, curseur adapté ; objet sélectionné : couleur d'accent et poignées.
- Glisser : déplacer (une étape d'annulation) ; poignées pour redimensionner ; double-clic ou Alt + clic pour ajouter / retirer un nœud.
- Clic droit : menu contextuel (dupliquer, convertir, supprimer…).
- Molette : zoom autour du curseur ; Espace + glisser ou outil Main : déplacer la vue.
- Les cotes saisies dans l'inspecteur sont exactes ; le canevas sert à placer, l'inspecteur à préciser.

## Premier lancement et aide

- Poste neuf : un assistant court (FabSpeed : langue et thème, mot de passe, machine, premier calcul commenté sur les vraies valeurs) ; revisitable depuis l'aide. Une application plus simple peut se contenter d'un **projet exemple** chargé au premier lancement, accompagné de **bulles de premier lancement** (FabVents R-049 : trois bulles — Fichier → Galerie, outils du canevas, Exporter ; voir [composants.md](composants.md#bulle-de-premier-lancement)).
- « Poste neuf » = aucun document mémorisé (`<app>.project.v<n>` absent) et visite jamais fermée (`<app>.tour.v1`). Un poste qui a déjà un document ne voit jamais les bulles (les captures automatisées chargent un projet et ne les voient pas) ; stockage indisponible : pas de bulles (leur fermeture ne pourrait pas être retenue).
- Aide (`?`) : les étapes numérotées du flux de travail (un titre en gras et une ou deux phrases chacune), un lexique des termes métier, la légende des étiquettes, le tableau **complet** des raccourcis par groupe (outils et canevas, fichier et application, clavier et champs ; colonne des touches de même largeur dans tous les groupes), « Revoir la visite guidée » et un lien vers la documentation (le README du dépôt tant qu'il n'y a pas de documentation utilisateur). Une page qui défile, pas un manuel.
- Les infobulles sont la documentation principale : chaque libellé technique a son ⓘ.

## Retours visuels

| Situation | Retour |
| --- | --- |
| Action réussie sans effet visible (copie, sauvegarde) | Toast 2,6 s |
| Changement visible (valeur, géométrie) | Aucun message : le résultat parle |
| Valeur adaptée par le moteur | Remarque repliée, compteur |
| Risque pour la pièce ou la machine | Avertissement orange visible, icône + phrase |
| Calcul impossible | Erreur rouge, champ souligné, export désactivé avec la raison |
| Chargement | Pastille orange dans la barre d'état ; écran d'accueil sobre (texte muted centré) au démarrage |

Animations : 120 ms (chevrons, fondu d'infobulle), 160 ms (apparition d'un toast). Une progression peut employer un mouvement discret et utile ; respecter `prefers-reduced-motion` et conserver un état textuel.

## Tâches longues et propositions

Afficher étapes, état et erreurs réels, avec annulation seulement si elle est prise en charge. Une proposition reste distincte du document jusqu’à son application explicite ; voir [beautiful-ui.md](beautiful-ui.md).
