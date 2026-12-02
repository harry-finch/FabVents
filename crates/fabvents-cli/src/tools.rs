//! Opérations communes à la ligne de commande et au serveur MCP : lire un
//! projet, le mesurer, viser un taux d'ouverture, l'exporter.

use fabvents_core::export::{self, step};
use fabvents_core::solve::{solve_open_ratio, SolveParam};
use fabvents_core::{engrave, Pipeline, Project};
use serde_json::{json, Value};

/// Formats d'export (`engrave_svg`, `engrave_dxf` : gravure seule).
pub const FORMATS: [&str; 8] = [
    "svg",
    "dxf",
    "engrave_svg",
    "engrave_dxf",
    "step",
    "step_zip",
    "png",
    "project",
];

pub fn read_project(text: &str) -> Result<Project, String> {
    Project::from_json(text).map_err(|e| format!("projet illisible ({})", e.code()))
}

/// Mesures, statistiques, messages du moteur et empreinte de la géométrie
/// (la même que celle de l'interface, calculée en WebAssembly).
pub fn report(project: &Project) -> Value {
    let mut pl = Pipeline::new();
    let f = pl.compute(project);
    json!({
        "metrics": f.metrics,
        "stats": f.stats,
        "issues": f.issues,
        "fingerprint": f.fingerprint(),
        "engraving": {
            "metrics": f.engraving.metrics,
            "fingerprint": fabvents_core::engrave::fingerprint(&f.engraving.strokes),
            "lines": project
                .engraving
                .layers
                .iter()
                .filter_map(|l| {
                    fabvents_core::engrave::line_count(l, &project.plate)
                        .map(|n| (l.id.to_string(), json!(n)))
                })
                .collect::<serde_json::Map<String, Value>>(),
            // Truchet ajusté au masque (R-052) : côté réel, colonnes, rangées.
            "tiles": project
                .engraving
                .layers
                .iter()
                .filter_map(|l| {
                    fabvents_core::engrave::truchet_fit(l, &project.plate)
                        .map(|f| (l.id.to_string(), json!(f)))
                })
                .collect::<serde_json::Map<String, Value>>(),
        },
        "plate": { "width": project.plate.extent().x, "height": project.plate.extent().y, "thickness": project.plate.thickness },
    })
}

/// Contenu d'un export (texte ou octets) et son extension.
pub fn export_bytes(
    project: &Project,
    format: &str,
    png_width: u32,
) -> Result<(Vec<u8>, &'static str), String> {
    let mut pl = Pipeline::new();
    let f = pl.compute(project);
    if f.has_errors() && format != "project" {
        let codes: Vec<&str> = f
            .issues
            .iter()
            .filter(|i| i.severity == fabvents_core::Severity::Error)
            .map(|i| i.code)
            .collect();
        return Err(format!(
            "le motif contient des erreurs : {}",
            codes.join(", ")
        ));
    }
    if format.starts_with("engrave_") && f.engraving.strokes.is_empty() {
        return Err("aucun trait de gravure à exporter (calques `engraving.layers` vides, masqués ou hors de la plaque)".into());
    }
    let now = timestamp();
    Ok(match format {
        "engrave_svg" => (
            export::svg::svg_engraving(&export::Drawing::new(project, &f)).into_bytes(),
            "svg",
        ),
        "engrave_dxf" => (
            export::dxf::dxf_engraving(&export::Drawing::new(project, &f)).into_bytes(),
            "dxf",
        ),
        "svg" => (
            export::svg::svg(&export::Drawing::new(project, &f)).into_bytes(),
            "svg",
        ),
        "dxf" => (
            export::dxf::dxf(&export::Drawing::new(project, &f)).into_bytes(),
            "dxf",
        ),
        "step" => (
            step::step_file(project, &f, &now)
                .map_err(String::from)?
                .into_bytes(),
            "step",
        ),
        "step_zip" => (
            step::step_zip(project, &f, &now).map_err(String::from)?,
            "zip",
        ),
        "png" => (crate::render::png(project, &f, png_width)?, "png"),
        "project" => (project.to_json_pretty().into_bytes(), "fabvents.json"),
        other => {
            return Err(format!(
                "format inconnu « {other} » (attendus : {})",
                FORMATS.join(", ")
            ))
        }
    })
}

/// Gabarits de ventilateur et motifs de la galerie, un par ligne
/// (`fabvents template --list`).
pub fn template_list() -> String {
    use std::fmt::Write;
    let mut s = String::from("Grilles de ventilateur (fabvents template <taille>) :\n");
    for (size, ..) in fabvents_core::templates::FANS {
        let _ = writeln!(s, "  {size:<12} grille de ventilateur {size} mm");
    }
    s.push_str("\nGalerie de motifs (fabvents template <motif> [--on <projet.json>]) :\n");
    for m in &fabvents_core::gallery::MOTIFS {
        let _ = writeln!(s, "  {:<12} {} — {}", m.id, m.title, m.description);
    }
    s
}

/// Motifs de la galerie (serveur MCP).
pub fn gallery_json() -> Value {
    Value::Array(
        fabvents_core::gallery::MOTIFS
            .iter()
            .map(|m| json!({ "id": m.id, "title": m.title, "description": m.description }))
            .collect(),
    )
}

/// Préréglages de gravure, un par ligne (`fabvents engrave --list`).
pub fn engrave_list() -> String {
    use std::fmt::Write;
    let mut s =
        String::from("Préréglages de gravure (fabvents engrave <projet.json> --preset <id>) :\n");
    for p in &engrave::presets::PRESETS {
        let _ = writeln!(s, "  {:<22} {} — {}", p.id, p.title, p.description);
    }
    s.push_str("\nGénérateurs (--generator <nom>) : ");
    s.push_str(&fabvents_core::project::GENERATORS.join(", "));
    s.push_str("\nTirage au hasard reproductible : --random <graine>\n");
    s.push_str("Portrait guilloché (vagues serrées dont l'amplitude suit une image) : --portrait [id de l'image]\n");
    s
}

/// Préréglages de gravure (serveur MCP).
pub fn engrave_presets_json() -> Value {
    json!({
        "presets": engrave::presets::PRESETS
            .iter()
            .map(|p| json!({ "id": p.id, "title": p.title, "description": p.description }))
            .collect::<Vec<_>>(),
        "generators": fabvents_core::project::GENERATORS,
    })
}

/// Ce qu'un calque de gravure reçoit.
pub enum EngraveSource<'a> {
    /// Préréglage par identifiant.
    Preset(&'a str),
    /// Tirage au hasard de graine donnée.
    Random(u64),
    /// Générateur à ses réglages de départ.
    Generator(&'a str),
    /// Portrait guilloché (R-035) : vagues serrées dont l'amplitude suit
    /// l'image donnée (la première image du projet à défaut).
    Portrait(Option<u32>),
}

/// Projet dont le calque `layer` (le premier à défaut ; un calque sur la
/// zone utile s'il n'y en a aucun) reçoit le générateur demandé, adapté à
/// son masque.
pub fn engrave_apply(
    p: &Project,
    layer: Option<u32>,
    src: EngraveSource,
) -> Result<Project, String> {
    let mut q = p.clone();
    if q.engraving.layers.is_empty() && layer.is_none() {
        q.engraving
            .layers
            .push(fabvents_core::project::EngraveLayer::default());
    }
    let l = match layer {
        Some(id) => q
            .engraving
            .layers
            .iter_mut()
            .find(|l| l.id == id)
            .ok_or_else(|| format!("calque de gravure {id} introuvable"))?,
        None => &mut q.engraving.layers[0],
    };
    if let EngraveSource::Portrait(image) = src {
        let id = l.id;
        let image = engrave::presets::portrait_image(&q, image).ok_or_else(|| match image {
            Some(i) => format!("contrôleur image {i} introuvable"),
            None => "aucun contrôleur image dans le projet (portrait guilloché)".to_string(),
        })?;
        engrave::presets::portrait(&mut q, id, image).map_err(String::from)?;
        return Ok(q);
    }
    l.generator = match src {
        EngraveSource::Portrait(_) => unreachable!(),
        EngraveSource::Preset(id) => engrave::presets::find(id)
            .ok_or_else(|| format!("préréglage inconnu « {id} » (fabvents engrave --list)"))?
            .generator(l, &p.plate),
        EngraveSource::Random(seed) => engrave::presets::random(seed, l, &p.plate),
        EngraveSource::Generator(kind) => engrave::presets::for_kind(kind, l, &p.plate)
            .ok_or_else(|| {
                format!(
                    "générateur inconnu « {kind} » ({})",
                    fabvents_core::project::GENERATORS.join(", ")
                )
            })?,
    };
    Ok(q)
}

/// Projet dont la disposition Chemin prend pour source le générateur
/// guilloché demandé (R-036), adapté à ses perforations (unité d'écart =
/// espacement le long du tracé) ; masque et centre de la source gardés si
/// elle est déjà guillochée (zone utile, centre du masque sinon).
pub fn engrave_apply_path(p: &Project, src: EngraveSource) -> Result<Project, String> {
    use fabvents_core::project::{GuillocheSource, Layout, PathSource};
    let Layout::Path(l) = &p.layout else {
        return Err("la disposition n'est pas un Chemin (`layout.mode` = `path`)".into());
    };
    let (_, fit) = engrave::source::fit(p);
    let generator = match src {
        EngraveSource::Portrait(_) => {
            return Err(
                "le portrait guilloché s'applique à un calque de gravure, pas au Chemin".into(),
            )
        }
        EngraveSource::Preset(id) => engrave::presets::find(id)
            .ok_or_else(|| format!("préréglage inconnu « {id} » (fabvents engrave --list)"))?
            .build(&fit),
        EngraveSource::Random(seed) => engrave::presets::random_fit(seed, &fit),
        EngraveSource::Generator(kind) => engrave::source::for_kind(p, kind).ok_or_else(|| {
            format!(
                "générateur inconnu « {kind} » ({})",
                fabvents_core::project::GENERATORS.join(", ")
            )
        })?,
    };
    let mut source = match &l.source {
        PathSource::Guilloche(g) => g.clone(),
        _ => GuillocheSource::default(),
    };
    source.generator = generator;
    let mut q = p.clone();
    if let Layout::Path(l) = &mut q.layout {
        l.source = PathSource::Guilloche(source);
    }
    Ok(q)
}

/// « Convertir en tracés » (R-036) : le Chemin prend pour tracés dessinés
/// les courbes de sa source guillochée ; géométrie des perforations
/// inchangée.
pub fn convert_paths(p: &Project) -> Result<Project, String> {
    engrave::source::freeze(p).map_err(|e| match e.code {
        "layout.not_path" => "la disposition n'est pas un Chemin".to_string(),
        "layout.path_drawn" => "le Chemin a déjà des tracés dessinés (source `drawn`)".to_string(),
        code => format!(
            "source du Chemin en erreur : {code}{}",
            e.field.map(|f| format!(" ({f})")).unwrap_or_default()
        ),
    })
}

pub fn parse_param(s: &str) -> Result<SolveParam, String> {
    match s {
        "size" | "taille" => Ok(SolveParam::Size),
        "spacing" | "espacement" => Ok(SolveParam::Spacing),
        o => Err(format!("réglage inconnu « {o} » (size ou spacing)")),
    }
}

/// Projet réglé pour viser `target` % d'ouverture, et le bilan.
pub fn solve(
    project: &Project,
    target: f64,
    param: SolveParam,
) -> Result<(Project, Value), String> {
    let (p, s) = solve_open_ratio(project, target, param).map_err(String::from)?;
    Ok((p, serde_json::to_value(&s).map_err(|e| e.to_string())?))
}

/// Date ISO 8601 (UTC) pour l'en-tête STEP, sans dépendance d'horloge
/// calendaire : secondes depuis 1970 converties à la main.
fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Jours depuis 1970 → date (algorithme de H. Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// Guide du format de projet pour un agent (outil `fabvents_guide`).
pub const GUIDE: &str = r#"# Projet FabVents (format JSON `fabvents.project`)

Unités : millimètres et degrés. Origine en bas à gauche de la plaque, Y vers le haut.
Partez d'un projet existant (outil `fabvents_new_project`) et modifiez seulement ce qui compte ; les champs absents prennent leur valeur par défaut. La galerie (`fabvents_gallery`) propose une quinzaine de motifs réussis (nid d'abeille, persiennes, grille d'enceinte, Fibonacci, coquille, vagues de fentes, triangles alternés, vannerie, vagues, labyrinthe, empreinte, feuille, Truchet, bois, tourbillon) : `fabvents_new_project` avec `kind: gallery` et `motif` en donne le projet, sur la plaque d'un `project` existant si besoin (motif adapté à sa zone utile, le reste gardé) — un bon point de départ à retoucher.

- `plate` : `outline` (`rectangle`, `circle`, `ellipse`, `custom` + `custom: [{x,y}…]`), `width`, `height`, `corner_radius`, `margin` (bande sans perforation), `thickness`, `zone` (`{"type":"plate"}`, `{"type":"circle","center":{x,y},"diameter"}`, `{"type":"rectangle","center","width","height","corner"}`).
- `perforate` (R-038, absent : `true`) : `false` donne une plaque sans perforation, seulement gravée (cadran, plaque signalétique, décor). `layout`, `shape`, `edge` sont gardés tels quels mais ni calculés ni contrôlés (aucun message sur les perforations, pas même `holes.none`), le motif revient à l'identique avec `true` ; la couche `engraving` est inchangée (masque `zone` : toujours plaque moins la marge ∩ `zone`) ; exports : SVG / DXF avec la gravure, le contour et les trous de fixation, STEP : la plaque pleine percée de ses trous de fixation. Le solveur est refusé (`solve.no_perforation`). Un motif de la galerie appliqué remet `perforate` à `true`.
- `layout.mode` :
  - `grid` : `pattern` (`square`, `hexagonal`, `staggered`), `pitch_x`, `pitch_y`, `angle`, `offset_x`, `offset_y`, `row_twist`, `col_twist`, `alternate` (alternance une case sur deux : `{"mode": "checker"|"rows"|"columns", "rotation": degrés (90 par défaut), "offset_x", "offset_y"}` en mm dans le repère de la grille ; vannerie de fentes : `checker` + 90 ; triangles alternés : `square`, `pitch_y` = `pitch_x`·√3, `checker`, 180, `offset_y` = `pitch_y` / 3, triangle `polygon` 3 côtés de taille ≤ 4·`pitch_x`/√3 − 2·nervure), `wave` (ondulation, absente par défaut : `{"axis": "rows"|"columns", "amplitude": mm (2, ≥ 0), "wavelength": mm (40, > 0), "phase": degrés ajoutés d'une ligne à la suivante (0 ; 180 : lignes voisines en opposition), "along": pas mesuré le long de la vague (true), "orient": formes selon la tangente (true)}` dans le repère de la grille, compatible avec l'angle, les torsions et l'alternance) ;
  - `random` : `spacing`, `seed` ; `spiral` : `kind` (`archimedean` par défaut : `pitch` = écart entre spires ; `logarithmic` : `growth` = croissance du rayon par tour en fraction, 0.5 = 50 %, > 0, `start` > 0), `spacing`, `spacing_mode` (`constant` ; `proportional` : espacement × rayon / `start`, motif autosimilaire, `start` > 0), `start`, `clockwise`, `orient` ; `concentric` : `pitch`, `spacing`, `start`, `phase`, `orient`, `polygon` (anneaux polygonaux, absent : cercles : `{"sides": 3 à 12 (6), "rotation": degrés (0 : un côté à plat en bas), "vertices": une perforation sur chaque sommet (true)}` ; `start` et `pitch` se mesurent alors entre côtés parallèles) ; `fibonacci` : `spacing`, `divergence` ; `cross_hatch` : `step`, `line_spacing`, `angle`, `cross` ; `path` : `paths` (courbes), `spacing`, `rows`, `row_gap`, `orient`, `source` (R-036, absent : `{"type": "drawn"}`, les tracés dessinés `paths`) : `{"type": "guilloche", "generator": {générateur de gravure, voir `engraving`}, "mask": {masque, voir `engraving`}, "center": {x,y}}` (courbes d'un générateur guilloché propre au Chemin ; `paths` est alors gardé mais ignoré) ou `{"type": "layer", "layer": id}` (courbes du générateur du calque de gravure `id`, avec son masque, son centre et sa modulation par les contrôleurs : elles suivent ses réglages en direct). Courbes prises avant l'évitement des perforations, découpées par le masque, à 0,8 µm au plus des courbes exactes ; les perforations y sont posées comme sur des tracés dessinés (espacement le long de la courbe = base du canal Espacement, rangées parallèles, orientation, canaux Taille, Angle et Forme) ; des trous de courbes voisines qui se chevauchent sont fusionnés et signalés (`holes.merged`). Erreurs : `layout.path_layer_missing` (calque introuvable), `layout.path_layer_invalid` (calque en erreur), réglages de la source (`layout.source.<réglage>`). Préréglages et tirage pour la source : outil `fabvents_engraving` avec `path: true` (écarts à l'échelle de l'espacement des perforations) ; « Convertir en tracés » : outil `fabvents_convert_paths` (géométrie des trous identique) ;
  - `contour` (le long du contour : rangées parallèles au contour de la zone utile, plaque moins la marge ∩ `zone`, obtenues par décalages successifs vers l'intérieur, coins rentrants arrondis ; utile avec un contour `custom` importé) : `pitch` (pas entre rangées, mm, > 0), `spacing` (le long d'une rangée, mm, base du canal Espacement ; perforations réparties régulièrement sur chaque rangée fermée, en partant du point le plus proche du milieu du bas de la zone), `start` (retrait de la première rangée depuis le contour, mm, ≥ 0 ; absent : `pitch / 2`, des perforations entières y tiennent ; la rangée k est à `start + k·pitch`), `rows` (nombre maximal de rangées, 0 : jusqu'au remplissage), `stagger` (une rangée sur deux décalée d'un demi-espacement), `orient` (formes selon la rangée, true), `around_features` (les rangées font aussi le tour des trous de fixation et des zones réservées, à la distance de leur garde). Une rangée qui se scinde donne une rangée par boucle. Une perforation n'est pas posée à moins de 0,6 × min(espacement, pas) d'une autre (coins aigus, fond étroit) : info `layout.rows_crowded` (nombre). Le solveur règle `spacing` (`pitch` suit) ;
  - pas lié à la taille (`grid`, `cross_hatch`, `random`, `spiral`, `concentric`, `fibonacci`, `path`, `polar`, `contour`) : `pitch_link` (absent : pas libre en mm) = `{"mode": "free"|"proportional"|"gap", "factor": 1.5, "factor_across": 1.5, "gap": 1.5, "gap_across": 1.5}`. Taille de référence d = diamètre du cercle circonscrit à la forme (centré sur son point de pose). `proportional` : pas = facteur × d (> 0) ; `gap` : pas = d + écart (mm, ≥ 0), une nervure constante. Valeurs « le long » (`factor`, `gap`) : `pitch_x` de la grille, `step` des hachures, espacement le long d'une spirale, d'un anneau, d'un chemin, espacement de l'aléatoire et de Fibonacci, écart entre anneaux des rayons ; valeurs « entre » (`*_across`) : `pitch_y` de la grille carrée ou décalée, `line_spacing` des hachures, `pitch` de la spirale d'Archimède, des anneaux et du contour, `row_gap` du chemin. Grille, hachures et distances « entre » suivent la taille de base ; les espacements « le long » des dispositions à espacement libre suivent la taille locale (canal Taille au point). Le canal Espacement est alors inactif et les champs de pas en mm sont ignorés. Le solveur règle le facteur ou l'écart (`param: spacing`) ; en `proportional`, régler la taille est refusé (`solve.size_proportional`) : le taux n'en dépend pas ;
  - `voronoi` : `spacing` (taille des cellules : côté d'une cellule ronde de même aire), `relax`, `seed`, `rib` (nervure), `fillet`, `stretch` (étirement des cellules, 1 à 5, absent : 1 ; cellules calculées dans un espace comprimé de ce facteur puis ramenées sur la plaque, nervure et congé exacts sur la plaque), `stretch_angle` (direction de l'étirement, degrés) ;
  - `mesh` (maillage, nid d'abeille à nervure réglée ; la disposition donne la forme des trous) : `cell` (`hexagon`, `square`, `triangle`, `rhombus`), `pitch` (diamètre du cercle inscrit dans la cellule, nervure comprise : entraxe pour l'hexagone et le carré ; taux d'ouverture à congé nul = ((pitch − rib) / pitch)²), `rib` (nervure, base du canal Taille), `fillet` (congé ; le canal Forme le mène de cette valeur au cercle inscrit, `morph` de 0 à 1, sans forme cible), `angle`, `acute` (angle aigu du losange, 30 à 90), `offset_x`, `offset_y` ; canaux Espacement et Angle sans effet ; `layout.fillet_limited` si le congé dépasse le cercle inscrit (la cellule devient ce cercle) ;
  - `polar` (rayons, réseau polaire : perforations alignées sur des rayons) : `spokes` (2 à 360), `count` (`fixed` : même nombre sur chaque anneau ; `doubling` : le nombre double dès que l'écart le long de l'anneau dépasse le double de celui du premier anneau), `pitch` (écart entre anneaux, base du canal Espacement), `start` (0 : une perforation au centre), `twist` (degrés ajoutés à chaque anneau : rayons courbes), `orient` (`none`, `radial`, `tangential`), `offset_x`, `offset_y` ;
  - `flow` : `spacing` (écart des lignes), `angle`, `width` (rubans), `ends` (`round`, `flat`), `fill` (semis complet : `true` pour un projet nouveau ; absent ou `false`, lignes semées sur la seule transverse du centre comme avant la v1.3), `turbulence` (`{"amplitude": degrés 0 à 90, "scale": taille des motifs du bruit en mm, "seed"}` : le bruit tourne la direction), `wave` (`{"amplitude": degrés 0 à 90, "wavelength": mm}` : direction + amplitude · sin le long de la direction de base ; autour d'un centre, nombre entier d'ondes par tour), `swirl` (`{"center": {x, y}, "inward": degrés −90 à 90}` : lignes tangentes aux cercles autour du centre, tournées de `inward` vers lui — 0 : cercles, > 0 : spirale qui rentre, ±90 : rayons ; `angle` n'est plus que la référence du canal Angle, qui ajoute son écart). Dès que `fill`, `turbulence`, `wave` ou `swirl` est présent, deux rubans (et deux passages d'une même ligne) restent séparés d'au moins `fabrication.min_bridge` et une ligne ne se referme jamais sur elle-même (pas d'îlot) ;
  - `turing` (labyrinthe de Turing, réaction-diffusion de Gray-Scott ; la disposition donne la forme des trous, contours lisses découpés au bord de la zone quel que soit `edge`) : `preset` (`labyrinth`, `fingerprint` : bandes orientées avec fourches, `spots` : taches, `stripes` : bandes parallèles), `scale` (mm, > 0 : largeur d'une bande à 50 % d'ouverture, rayon d'une tache ; base du canal Espacement = échelle locale), `open` (taux d'ouverture visé en %, dans ]0, 100[, rapporté à l'aire de la plaque ; base du canal Taille = taux local, `target` en %), `smoothing` (0 à 1, lissage des contours), `angle` (direction des bandes en degrés, base du canal Angle ; `fingerprint` et `stripes` seulement), `seed`. Changer `open` ou `smoothing` ne relance pas la simulation. Erreur `layout.too_fine` si la simulation serait trop lourde (échelle trop petite pour la plaque) ; `layout.open_limited` si la zone perforable est trop petite pour le taux visé ; les îlots de matière sont comptés (`holes.islands`). Le solveur règle `open` (`param: size`) ;
  - `veins` (nervures de feuille : arborescences par colonisation de l'espace, fentes effilées, une découpe par racine, sans îlot ; la disposition donne la forme des trous, découpés au bord de la zone quel que soit `edge`) : `roots` (`points` : racines `points` [{x,y}…], sans point une racine au milieu du bas de la zone utile ; `bottom` : racines réparties le long du bas de la zone utile, tous les six écarts), `spacing` (écart entre branches voisines d'axe à axe, mm, base du canal Espacement = densité locale), `coverage` (%, dans ]0, 100] : part des attracteurs gardés), `depth` (profondeur de ramification, 0 à 16), `trunk` (largeur au tronc, mm, base du canal Taille = largeur locale), `tip` (largeur aux pointes, mm), `smoothing` (0 à 1), `angle` (direction de croissance privilégiée en degrés, base du canal Angle), `bias` (force de cette direction, 0 à 1), `seed`. Deux branches restent séparées d'au moins `fabrication.min_bridge` (une branche qui ne le peut pas s'arrête) et s'arrêtent avant la marge, les trous de fixation et les zones réservées (avec leur garde). Avertissement `layout.roots_blocked` (nombre de racines hors de la zone utile ou sans place). Pas de solveur (`solve.unsupported`) ;
  - `truchet` (tuiles de Truchet : labyrinthe de fentes à bouts ronds sur un réseau de tuiles carrées, sans îlot ; la disposition donne la forme des trous, contours exacts en arcs) : `tile` (`arcs` : deux quarts de cercle centrés sur deux coins opposés ; `diagonals` : une fente diagonale), `side` (côté de tuile, mm), `width` (largeur de fente, mm, base du canal Taille = largeur locale), `bridge` (pont, mm, > 0 : chaque fente s'arrête à `bridge / 2` du bord de sa tuile, deux fentes de tuiles voisines restent séparées d'au moins `bridge`), `proportion` (0 à 1 : part des tuiles dans l'orientation B, tirées selon `seed` ; orientation A : arcs autour des coins bas gauche et haut droit, diagonale de haut gauche à bas droit ; B : tournée d'un quart de tour), `seed`, `angle` (rotation du réseau), `offset_x`, `offset_y` (une tuile est centrée sur le centre de la plaque plus ce décalage). Canal Forme piloté par au moins un contrôleur (image, bruit… `morph.target` 1) : il impose l'orientation, B au-dessus de 0,5, et `proportion` n'agit plus ; une image en deux tons dessine ainsi dans le labyrinthe. Canaux Espacement et Angle sans effet ; `edge` s'applique fente par fente (`center` : milieu de la fente). Erreur `layout.tile_too_small` si `side` ≤ (`width` + `bridge`)·√2 (arcs) ou `width` + `bridge` (diagonales) ; avertissements `layout.bridge_thin` (pont plus étroit que `fabrication.min_bridge`) et `layout.slots_too_wide` (fentes retirées car le canal Taille les rend trop larges pour leur tuile). Le solveur règle `width` (`param: size`) ou `side` (`param: spacing`) ;
  - `script` : `source` (script Rhai qui renvoie des points), `params` (curseurs).
- `shape` : `kind` (`{"type":"circle"}`, `{"type":"rectangle","aspect","corner"}`, `{"type":"polygon","sides"}`, `{"type":"star","points","inner"}`, `{"type":"slot","aspect"}`, `{"type":"ellipse","aspect"}` (hauteur = taille × aspect), `{"type":"diamond","aspect","corner"}` (losange, congé en mm), `{"type":"cross","arm","corner"}` (croix d'envergure = taille, bras = taille × arm < 1, congé des coins extérieurs), `{"type":"chevron","opening","thickness","corner"}` (pointé vers +X, envergure = taille, opening en degrés, épaisseur = taille × thickness < cos(opening/2)/2), `{"type":"leaf","aspect","tip"}` (feuille, longueur = taille, largeur = taille × aspect ≤ 1, pointes arrondies de tip mm), `{"type":"bridged_ring","width","bridges","bridge"}` (anneau à ponts : diamètre extérieur = taille, largeur = taille × width < 0,5, 2 à 12 ponts de bridge mm ; chaque arc est une perforation ; ni forme ni cible du canal Forme), `{"type":"custom","layers":[…],"pivot":{x,y}}`), `size` (mm), `rotation`, `morph` (forme cible du canal Forme), `scatter` (dispersion trou par trou, après les canaux : `{"size": part (0,2 = ± 20 %, < 1), "angle": ± degrés, "position": ± mm, "seed"}` ; sans effet en Voronoï, maillage, lignes fluides, labyrinthe de Turing, nervures et Truchet).
- `edge` : `center`, `whole` (trous entiers seulement), `clip` (découpe au bord).
- `fabrication` : `min_size`, `min_bridge` (nervure mini), `draft` (dépouille STEP, degrés), `tiles` ([colonnes, rangées] de l'export STEP).
- `controllers` : `[{ "id", "name" (facultatif, R-048 : nom donné par l'utilisateur, « Centre » ; absent : « Point 1 »… ; sans effet sur la géométrie), "geometry": {"type":"point","at":{x,y}} | {"type":"line","a","b"} | {"type":"circle","center","radius"} | {"type":"noise","scale","octaves","seed","offset":{x,y}} | …, "size"|"spacing"|"angle"|"morph": {"reach": mm, "target": valeur} }]`. Près du contrôleur, le canal va vers `target` (taille en mm, espacement en mm, angle en degrés, morphing de 0 à 1).
- Répétition (`repeat`, contrôleurs géométriques seulement) : `{"period": mm (> 0), "wave": "sine"|"triangle"|"square"|"saw", "phase": degrés, "everywhere": bool}` dans une influence ; poids = onde(distance / période + phase / 360) × atténuation (la portée est l'enveloppe ; `everywhere` la supprime). Ondes concentriques (point, cercle), bandes parallèles (ligne `extend`), bandes qui suivent une courbe ; `square` sur le canal Angle avec `target` 90 : bandes de fentes à 0° et 90°.
- Contrôleur Bruit (`noise`) : bruit lissé sur toute la plaque, sans portée (`reach` ignoré) ; `scale` = taille des motifs (mm, > 0), `octaves` de 1 à 6 ; ses maxima atteignent `target`. Options de l'influence : `contrast` (1 par défaut), `invert` (minima vers la cible), `hard_edge` (seuil), `symmetric` (angle : de `target` à son opposé), `step`, `cull`.
- Contrôleur Image (`image`) : `{"type":"image","at":{x,y} (coin bas gauche),"width","height" (mm),"raster":{"width","height" (px, ≤ 512 × 512),"luma": octets de luminance en base64, ligne du haut d'abord}}`, sans portée ; les zones sombres atteignent `target`. Options de l'influence, dans cet ordre : `black`, `white` (niveaux 0 à 255, `black` < `white`, défaut 0 et 255 : la plage est étalée), `gamma` (> 0, défaut 1 : luminance^(1/gamma), plus grand éclaircit), `edges` (`{"width": mm ≥ 0}` : mode Contours, le poids vient de la force des contours de l'image — gradient de Sobel après un léger flou, 1 sur le contour le plus fort — étendue sur `width` mm ; utile sur le canal Forme pour changer la forme des trous le long du contour d'un logo), `threshold` (0 à 255, défaut 0 = désactivé : luminance — ou force des contours — en deux niveaux), puis `invert`, `contrast`, `hard_edge`. Erreurs `value.out_of_range`, `controller.levels_inverted` ; ces options sur un autre contrôleur : avertissement `controller.image_options_ignored`.
- `features` : trous de fixation et zones réservées `[{ "id", "shape": {"type":"circle","center","diameter"} | {"type":"rectangle",…}, "cut": true|false, "clearance" }]`.
- `engraving` (couche de gravure, absente par défaut : traits fins gravés à la fraise en V, au laser en vectoriel ou au stylo d'un traceur, en plus des perforations) : `{"layers": [calque…], "feed": avance en mm/min (1000, temps estimé), "tolerance": simplification des traits en mm (0.005, ≥ 0.0001)}`. Un calque : `{"id", "generator": {…}, "mask": {"type": "zone"} (zone utile : plaque moins la marge ∩ zone perforée) | {"type": "dial", "center": {x,y}, "outer": rayon, "inner": rayon intérieur (0 : disque)} | {"type": "curve", "points": [{x,y}…], "closed": true, "fillets"}, "center": {x,y} (centre du générateur ; absent : centre du masque — centre du cadran ou de la boîte du masque), "visible": true, "guard": garde autour des perforations, trous de fixation et zones réservées (mm, 0.5), "tool": épaisseur d'outil (mm, 0.1)}`. Angles en degrés, θ compté autour du centre ; rayonnants : traits k ≥ 0 au rayon nominal R₀ + k·d, seuls ceux qui rencontrent le masque sont tracés. Générateurs (`type`) :
  - `waves` : `spacing` d (> 0), `amplitude` A (≥ 0), `wavelength` λ (> 0), `phase` α, `angle` — ligne k : y = k·d + A·sin(360·x/λ + k·α) dans le repère tourné de l'angle autour du centre ; `distortion` (R-050, absente : vagues régulières, au micron ; `intensity` 0 de même) : `{"intensity": déplacement maximal en mm (≥ 0), "scale": taille des ondulations du bruit en mm (> 0), "octaves": détails 1 à 4, "seed"}` — chaque ligne est déplacée perpendiculairement à sa direction de I·g/√(1 + g²), g = 0,75 × bruit fractal (celui du contrôleur Bruit) au point nominal / échelle, ajouté à l'ondulation (et à la modulation par les contrôleurs). Deux lignes voisines ne se croisent jamais : là où le bruit les rapprocherait sous l'épaisseur d'outil (`tool`, plus une marge selon la pente), elles sont écartées au plus près (régression isotone colonne par colonne : elles se resserrent en faisceau) et l'avertissement `engraving.amplitude_bounded` (champ `distortion.intensity`, `count` = points déplacés) le signale. `fabvents_compute` donne `engraving.lines` : `{"<id du calque>": nombre de lignes nominales qui traversent le masque}` pour chaque calque de vagues ;
  - `rosette` : `lobes` n (≥ 1), `radius` R₀ (≥ 0), `spacing` d, `amplitude` A, `phase` α, `damping` a (0 à 1), `harmonic` A₂ (≥ 0), `rank` m (≥ 1) — r = R₀ + k·d + A_k·sin(nθ + kα) + A₂_k·sin(m(nθ + kα)), A_k = A·(1 − a + a·min(1, R/R_ext)) (R_ext : distance du centre au point du masque le plus éloigné) ; courbes fermées ;
  - `barleycorn` (grain d'orge) : `lobes`, `radius`, `spacing`, `amplitude`, `phase` — deux ondes par k : R₀ + k·d ± A·sin(nθ + kα) ;
  - `moire` : `lobes` n, `symmetry` s (1 à 4), `radius` R₀ (centre dégagé), `spacing`, `amplitude`, `phase` — deux familles de mêmes rayons, n et n + s lobes ;
  - `compass` (rose des vents) : `lobes` n (2n pointes), `radius`, `spacing`, `amplitude`, `sharpness` p (> 0), `rotation` — r = R₀ + k·d + A·|cos(n(θ − rotation))|^p ;
  - `sunburst` (soleil) : `rays` N, `radius` R₀ (départ des rayons), `twist` τ (degrés au bord), `amplitude` A, `wavelength` λ (> 0), `rotation` — rayon i : centre + r·u(φ) + A·sin(360·r/λ)·u(φ + 90°), φ = rotation + 360·i/N + τ·r/R_ext, r de R₀ au bord ;
  - `spirals` : `kind` (`archimedean` : r = R₀ + `pitch`·θ/360, `pitch` > 0 ; `logarithmic` : r = R₀·`growth`^(θ/360), `growth` > 1, R₀ > 0, `golden`: true → rayon × φ à chaque quart de tour), `arms` N (bras décalés de 360/N), `radius` R₀, `amplitude` A et `lobes` m (modulation A·sin(mθ)), `counter` (autant de bras en sens contraire), `rotation` ;
  - `spirograph` : `kind` (`hypo` : roue dans l'anneau, Q < P ; `epi` : autour), `p` P et `q` Q (dents, 1 à 1000), `pen` h (stylo à h × rayon de la roue, ≥ 0), `radius` (rayon extérieur de la figure, > 0), `copies` (≥ 1), `shrink` (réduction du rayon par copie, mm), `turn` (rotation par copie), `rotation` — courbe fermée après Q/pgcd(P, Q) tours ;
  - `hobnail` (clous de Paris) : `cell` (`square` : familles à 90° ; `diamond` : à `angle`, entre 0 et 180 exclus), `spacing` d, `rotation` — deux familles de droites d'écart d ;
  - `truchet` (Truchet gravé, R-051) : `tile` (`arcs` : deux quarts de cercle de rayon `side`/2 centrés sur deux coins opposés ; `diagonals` : une diagonale), `side` (côté de tuile, mm, > 0), `angle` (rotation du réseau), `offset_x`, `offset_y` (la tuile (i, j) couvre [i·s, (i+1)·s] × [j·s, (j+1)·s] à partir du centre du générateur plus ce décalage), `proportion` (0 à 1 : part des tuiles dans l'orientation B, tirée par indices selon `seed` ; 0 ou 1 : motif régulier, le même pour toute graine ; A : arcs autour des coins bas gauche et haut droit, diagonale de haut gauche à bas droit ; B : tournée d'un quart de tour), `seed`, `symmetry` (`none` par défaut, `horizontal` : miroir haut ↔ bas, `vertical` : miroir gauche ↔ droite, `both` ; axes par l'origine du réseau, une tuile reflétée change d'orientation), `closed_edge` (R-052, absent : `false`, réseau coupé par le masque ; `true` dans les préréglages Truchet et pour un nouveau calque Truchet : seules les tuiles entières qui tiennent dans le masque avec une réserve d'une demi-tuile sont gardées, et les extrémités au bord de cet ensemble de tuiles sont refermées deux par deux — arcs de rayon `side`/2 centrés sur les sommets du bord d'une même parité : demi-cercle sur un bord droit, quart de cercle dans un coin rentrant, trois quarts autour d'un coin saillant — : avec `arcs`, toutes les courbes sont des boucles fermées, y compris le long d'un contour en escalier (cadran, tracé) ; avec `diagonals`, des côtés du bord en segments relient les extrémités deux par deux ; le masque ne coupe plus rien, seuls les obstacles (perforations, garde) interrompent les traits), `fit_mask` (R-052, absent : `false` ; `true` : réseau centré sur la boîte du masque dans son repère tourné, côté adapté pour un nombre entier de tuiles sur la plus grande dimension — entier le plus proche de L/`side` − 1 avec le bord fermé, de L/`side` sinon ; pair dans la direction d'un miroir —, `offset_x`/`offset_y` sans effet ; `fabvents_compute` donne `engraving.tiles` : `{"<id du calque>": {"side": côté réel en mm, "columns", "rows"}}`). Les arcs qui se raccordent forment un seul trait (boucles fermées, méandres ouverts) : moins de levées d'outil et de déplacements à vide. Seul canal suivi : Forme (`"follow": {"morph": true}`, sans `blend`) — au-dessus de 0,5, orientation B (une image en deux tons dessine dans le labyrinthe), `proportion` n'agit plus là. Exports : arcs exacts, fermetures comprises (DXF : *bulge*, SVG : commande `A`, au rayon réel du réseau ajusté). Erreur `value.must_be_positive` (`side`), `value.out_of_range` (`proportion`) ; `engraving.too_dense` (trop de tuiles, champ `side`).
  Préréglages (plus de vingt : médaillon grain d'orge, couronne des minutes, rosette des heures, soleil, spirale dorée, tournesol, spirographe 10:3, clous de Paris, tapisserie, moirés à 2, 3 ou 4 symétries, rose des vents, courbes de niveau, tissu, dunes — vagues distordues —, labyrinthe de Truchet, méandres réguliers, Truchet miroir…) et tirage au hasard reproductible (graine) : outil `fabvents_engraving`, qui les adapte au masque du calque. Les traits s'arrêtent toujours à la marge, évitent les contours découpés élargis de la garde, et sont ordonnés (plus proche voisin, sens alterné, depuis le coin bas gauche) ; `fabvents_compute` donne `engraving.metrics` (`strokes`, `length`, `travel` à vide en mm, `time` en s = (longueur + vide) / avance) et `engraving.fingerprint`. Calques masqués : ni exportés ni mesurés. Exports : la gravure sur le calque DXF `ENGRAVE` (couleur 7) et le groupe SVG `engrave` (trait `#000000`), écrits avant les découpes ; `engrave_svg` et `engrave_dxf` donnent la gravure seule. Erreurs du calque (`value.*`, `engraving.dial_inverted`, `engraving.wheel_too_large` : roue d'hypotrochoïde pas plus petite que l'anneau, `engraving.too_dense` : trop de points) : le calque n'est pas gravé, l'export est refusé ; avertissement `engraving.strokes_too_close` (`value` : plus petite distance, en mm, entre deux traits voisins qui ne se croisent pas, sous l'épaisseur d'outil) ; info `engraving.layer_empty` si un calque ne donne aucun trait.
  Modulation par les contrôleurs (R-035) : `"follow": {"size": true, "spacing": true, "angle": true, "morph": true}` dans un calque (absent : il ne suit rien, traits identiques). Les contrôleurs sont ceux du projet (un même contrôleur pilote perforations et gravure, avec la même cible), mélangés comme pour les perforations. Canal Taille → amplitude des traits en mm (base : l'amplitude du générateur ; spirographe : distance du stylo au centre de la roue ; une rosette garde le rapport de sa seconde harmonique) ; Espacement → écart entre traits voisins en mm (base : `spacing` ; lignes et anneaux seulement), intégré de proche en proche le long de la normale : les traits restent ordonnés ; Angle → déphasage ajouté en degrés (base 0) ; Forme → mélange de 0 à 1 avec `"blend": {générateur}` (second générateur, même nature : lignes `waves`/`hobnail` ou anneaux `rosette`/`barleycorn`/`moire`/`compass`) — son ondulation remplace peu à peu celle du calque, au même trait et au même point ; écart, angle, rayon de départ et centre restent ceux du calque. Clous de Paris : Espacement et Forme ; soleil et spirales : Taille et Angle ; spirographe : Taille ; Truchet : Forme seulement (orientation des tuiles, sans second générateur). Deux traits voisins d'une même famille (lignes, anneaux) ne se croisent jamais : là où ils le feraient, l'ondulation est bornée (avertissement `engraving.amplitude_bounded`, `count` = points bornés, champ `follow`). Erreurs : `engraving.blend_missing`, `engraving.blend_incompatible`, `engraving.spacing_not_positive` (écart piloté ≤ 0, par une cible symétrique) ; avertissement `engraving.follow_ignored` (canal que ce générateur ne suit pas, champ `follow.<canal>`). Portrait guilloché : outil `fabvents_engraving` avec `portrait` (identifiant d'un contrôleur image, ou `true` : la première image) — vagues serrées d'amplitude de base nulle qui suivent la Taille, image réglée (cible 0,42 écart, contraste 1,5).

Le moteur ne corrige jamais une valeur : lisez `issues` (code, gravité, champ). Une erreur empêche le calcul ; `bridge.thin` signale des nervures plus fines que `min_bridge`.
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn template_list_shows_fans_and_gallery() {
        let s = template_list();
        assert!(s.contains("120"));
        for m in &fabvents_core::gallery::MOTIFS {
            assert!(s.contains(m.id) && s.contains(m.title), "{}", m.id);
        }
    }

    #[test]
    fn guilloche_path_source_and_conversion() {
        let mut p = Project::example();
        assert!(engrave_apply_path(&p, EngraveSource::Preset("hour_rosette")).is_err());
        p.layout = fabvents_core::project::Layout::Path(fabvents_core::project::PathLayout {
            spacing: 6.0,
            ..Default::default()
        });
        assert!(convert_paths(&p).is_err());
        let q = engrave_apply_path(&p, EngraveSource::Preset("hour_rosette")).unwrap();
        let before = report(&q);
        assert!(before["metrics"]["holes"].as_u64().unwrap() > 0, "{before}");
        let r = convert_paths(&q).unwrap();
        assert_eq!(report(&r)["fingerprint"], before["fingerprint"]);
        assert!(engrave_apply_path(&p, EngraveSource::Portrait(None)).is_err());
    }

    #[test]
    fn a_plate_without_perforation_keeps_its_engraving() {
        let p = engrave_apply(
            &Project::example(),
            None,
            EngraveSource::Preset("hour_rosette"),
        )
        .unwrap();
        let on = report(&p);
        let off = Project {
            perforate: false,
            ..p.clone()
        };
        let text = serde_json::to_string(&off).unwrap();
        assert!(text.contains(r#""perforate":false"#));
        let off = read_project(&text).unwrap();
        let r = report(&off);
        assert_eq!(r["metrics"]["holes"], 0, "{r}");
        assert_eq!(r["issues"], json!([]), "{r}");
        assert!(r["engraving"]["metrics"]["strokes"].as_u64().unwrap() > 0);
        assert_ne!(r["engraving"]["fingerprint"], json!(null));
        assert!(on["metrics"]["holes"].as_u64().unwrap() > 0);
        let (dxf, _) = export_bytes(&off, "dxf", 0).unwrap();
        let dxf = String::from_utf8(dxf).unwrap();
        assert!(dxf.contains("ENGRAVE") && dxf.contains("CUT_OUTER"));
        assert!(export_bytes(&off, "step", 0).is_ok());
        assert_eq!(
            solve(&off, 30.0, SolveParam::Size).unwrap_err(),
            "solve.no_perforation"
        );
    }

    #[test]
    fn engraving_presets_apply_to_a_layer() {
        let s = engrave_list();
        for p in &engrave::presets::PRESETS {
            assert!(s.contains(p.id) && s.contains(p.title), "{}", p.id);
        }
        let p = Project::example();
        let q = engrave_apply(&p, None, EngraveSource::Preset("sunflower")).unwrap();
        assert_eq!(q.engraving.layers.len(), 1);
        assert_eq!(q.engraving.layers[0].generator.kind(), "spirals");
        let r1 = engrave_apply(&q, Some(1), EngraveSource::Random(7)).unwrap();
        let r2 = engrave_apply(&q, Some(1), EngraveSource::Random(7)).unwrap();
        assert_eq!(r1, r2);
        let fp = |p: &Project| report(p)["engraving"]["fingerprint"].clone();
        assert_eq!(fp(&r1), fp(&r2));
        let g = engrave_apply(&q, None, EngraveSource::Generator("hobnail")).unwrap();
        assert_eq!(g.engraving.layers[0].generator.kind(), "hobnail");
        // R-050, R-051 : Truchet gravé et vagues distordues, nombre de lignes
        // dans le rapport.
        let t = engrave_apply(&q, None, EngraveSource::Generator("truchet")).unwrap();
        assert_eq!(t.engraving.layers[0].generator.kind(), "truchet");
        assert!(
            report(&t)["engraving"]["metrics"]["strokes"]
                .as_u64()
                .unwrap()
                > 0
        );
        let d = engrave_apply(&q, None, EngraveSource::Preset("contour_lines")).unwrap();
        let rd = report(&d);
        let lines = rd["engraving"]["lines"].as_object().unwrap();
        assert!(lines.values().any(|n| n.as_u64().unwrap() > 10), "{rd}");
        // R-052 : bord fermé pour un nouveau calque Truchet ; réseau ajusté
        // au masque, côté réel dans le rapport.
        let mut f = t.clone();
        assert!(report(&f)["engraving"]["tiles"]
            .as_object()
            .unwrap()
            .is_empty());
        let fabvents_core::project::Generator::Truchet(g) = &mut f.engraving.layers[0].generator
        else {
            unreachable!()
        };
        assert!(g.closed_edge);
        g.fit_mask = true;
        let rf = report(&f);
        let tiles = &rf["engraving"]["tiles"][f.engraving.layers[0].id.to_string()];
        assert!(tiles["side"].as_f64().unwrap() > 0.0, "{rf}");
        assert!(tiles["columns"].as_u64().unwrap() > 1, "{rf}");
        assert!(engrave_apply(&q, Some(9), EngraveSource::Random(1)).is_err());
        assert!(engrave_apply(&q, None, EngraveSource::Preset("rien")).is_err());
        assert!(engrave_apply(&q, None, EngraveSource::Generator("rien")).is_err());
        // Portrait : refusé sans image, sinon vagues qui suivent la Taille.
        assert!(engrave_apply(&q, None, EngraveSource::Portrait(None)).is_err());
        let mut with_image = q.clone();
        with_image
            .controllers
            .push(fabvents_core::project::Controller::new(
                7,
                fabvents_core::project::Geometry::Image {
                    at: fabvents_core::geom::Vec2::new(50.0, 25.0),
                    width: 100.0,
                    height: 100.0,
                    raster: fabvents_core::project::Raster {
                        width: 2,
                        height: 1,
                        luma: fabvents_core::raster::base64_encode(&[0, 255]),
                    },
                },
            ));
        let r = engrave_apply(&with_image, None, EngraveSource::Portrait(None)).unwrap();
        assert!(r.engraving.layers[0].follow.size);
        assert_eq!(r.engraving.layers[0].generator.kind(), "waves");
        assert!(r.controllers.iter().any(|c| c.id == 7 && c.size.is_some()));
        assert!(report(&r)["issues"]
            .as_array()
            .unwrap()
            .iter()
            .all(|i| i["severity"] != "error"));
    }

    #[test]
    fn timestamp_is_iso() {
        let t = timestamp();
        assert_eq!(t.len(), 19);
        assert_eq!(&t[4..5], "-");
        assert_eq!(&t[10..11], "T");
        assert!(t.starts_with("20"));
    }

    fn engraved_example() -> Project {
        let mut p = Project::example();
        p.engraving
            .layers
            .push(fabvents_core::project::EngraveLayer::default());
        p
    }

    #[test]
    fn every_format_exports_the_example() {
        let p = engraved_example();
        for f in FORMATS {
            let (bytes, _) = export_bytes(&p, f, 300).unwrap();
            assert!(!bytes.is_empty(), "{f}");
        }
        // Sans gravure, l'export de la gravure seule est refusé.
        assert!(export_bytes(&Project::example(), "engrave_dxf", 300).is_err());
    }

    #[test]
    fn report_and_exports_carry_the_engraving() {
        let p = engraved_example();
        let r = report(&p);
        assert!(r["engraving"]["metrics"]["strokes"].as_u64().unwrap() > 10);
        assert!(r["engraving"]["metrics"]["time"].as_f64().unwrap() > 0.0);
        let (dxf, _) = export_bytes(&p, "dxf", 300).unwrap();
        let dxf = String::from_utf8(dxf).unwrap();
        assert!(dxf.find("\nENGRAVE\n").unwrap() < dxf.find("\nCUT_INNER\n").unwrap());
        let (only, _) = export_bytes(&p, "engrave_svg", 300).unwrap();
        let only = String::from_utf8(only).unwrap();
        assert!(only.contains("id=\"engrave\"") && !only.contains("cut-inner"));
    }
}
