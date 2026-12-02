//! Projet FabVents : tout ce qui décrit un motif, sérialisé en JSON
//! (fichier `.fabvents.json`, et métadonnées des SVG exportés).
//!
//! Le format est versionné (`format`, `version`). Un champ absent prend sa
//! valeur par défaut ; un projet d'une version plus récente est refusé plutôt
//! que lu à moitié.
//!
//! Versions : 1 (v0.1, grille, point et ligne, canaux Taille et Angle) ;
//! 2 (v0.2, six dispositions de plus, courbes, formes, image, options des
//! contrôleurs, canal Espacement) ; 3 (v0.3, contours ellipse et
//! personnalisé, zone perforée, trous de fixation et zones réservées,
//! découpe au contour) ; 4 et 5 (v0.4 à v1.0, fabrication, Voronoï, lignes
//! fluides, formes dessinées, disposition scriptée) ; 6 (v1.1, contrôleur
//! Bruit, dispersion des formes, dispositions Maillage et Rayons, six
//! formes de plus, pas lié à la taille ; v1.2 : dispositions Labyrinthe de
//! Turing, Nervures, Truchet et Le long du contour, sans changement de
//! version ; v1.4 : couche de gravure `engraving`, absente quand elle est
//! vide, et `perforate`, absent quand il est vrai). Les versions
//! précédentes se lisent telles quelles.

use crate::geom::Vec2;
use serde::{Deserialize, Serialize};

pub const FORMAT: &str = "fabvents.project";
pub const VERSION: u32 = 6;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub format: String,
    pub version: u32,
    pub name: String,
    pub plate: Plate,
    /// Perforer la plaque (R-038) : faux, aucune perforation, la plaque n'a
    /// que sa gravure ; la disposition et la forme sont gardées telles
    /// quelles. Absent quand il est vrai.
    #[serde(skip_serializing_if = "is_true")]
    pub perforate: bool,
    pub layout: Layout,
    pub shape: Shape,
    pub edge: EdgeMode,
    pub fabrication: Fabrication,
    pub controllers: Vec<Controller>,
    /// Trous de fixation et zones réservées.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<Feature>,
    /// Couche de gravure (traits gravés, v1.4) ; absente : aucune gravure.
    #[serde(skip_serializing_if = "is_default")]
    pub engraving: Engraving,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            version: VERSION,
            name: String::new(),
            plate: Plate::default(),
            perforate: true,
            layout: Layout::default(),
            shape: Shape::default(),
            edge: EdgeMode::Whole,
            fabrication: Fabrication::default(),
            controllers: Vec::new(),
            features: Vec::new(),
            engraving: Engraving::default(),
        }
    }
}

impl Project {
    /// Projet de démonstration : grille hexagonale dont les trous grandissent
    /// vers le centre de la plaque.
    pub fn example() -> Self {
        let plate = Plate::default();
        let c = plate.center();
        Self {
            controllers: vec![Controller {
                id: 1,
                geometry: Geometry::Point { at: c },
                size: Some(Influence::new(70.0, 7.0)),
                ..Controller::new(1, Geometry::Point { at: c })
            }],
            plate,
            ..Self::default()
        }
    }

    /// Lecture d'un projet JSON, avec contrôle du format et de la version.
    pub fn from_json(text: &str) -> Result<Project, ProjectError> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| ProjectError::Syntax(e.to_string()))?;
        match value.get("format").and_then(|f| f.as_str()) {
            Some(FORMAT) => {}
            _ => return Err(ProjectError::NotAProject),
        }
        let version = value.get("version").and_then(|v| v.as_u64()).unwrap_or(0);
        if version > VERSION as u64 {
            return Err(ProjectError::TooNew(version as u32));
        }
        let mut project: Project =
            serde_json::from_value(value).map_err(|e| ProjectError::Invalid(e.to_string()))?;
        project.version = VERSION;
        Ok(project)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("projet sérialisable")
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).expect("projet sérialisable")
    }

    pub fn next_controller_id(&self) -> u32 {
        self.controllers.iter().map(|c| c.id).max().unwrap_or(0) + 1
    }

    /// Identifiant libre pour un nouveau calque de gravure.
    pub fn next_engrave_layer_id(&self) -> u32 {
        self.engraving
            .layers
            .iter()
            .map(|l| l.id)
            .max()
            .unwrap_or(0)
            + 1
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectError {
    Syntax(String),
    NotAProject,
    TooNew(u32),
    Invalid(String),
}

impl ProjectError {
    /// Code stable, traduit par l'interface.
    pub fn code(&self) -> &'static str {
        match self {
            ProjectError::Syntax(_) => "project.syntax",
            ProjectError::NotAProject => "project.not_fabvents",
            ProjectError::TooNew(_) => "project.too_new",
            ProjectError::Invalid(_) => "project.invalid",
        }
    }
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProjectError::Syntax(e) => write!(f, "JSON illisible : {e}"),
            ProjectError::NotAProject => write!(f, "ce fichier n'est pas un projet FabVents"),
            ProjectError::TooNew(v) => write!(
                f,
                "projet de format {v}, plus récent que ce FabVents ({VERSION})"
            ),
            ProjectError::Invalid(e) => write!(f, "projet invalide : {e}"),
        }
    }
}

impl std::error::Error for ProjectError {}

// ---------------------------------------------------------------------------
// Plaque

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outline {
    Rectangle,
    /// Disque de diamètre `width`.
    Circle,
    /// Ellipse de `width` × `height`.
    Ellipse,
    /// Contour libre (`Plate::custom`), importé ou dessiné.
    Custom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plate {
    pub outline: Outline,
    pub width: f64,
    pub height: f64,
    /// Rayon des coins (rectangle).
    pub corner_radius: f64,
    /// Épaisseur de la plaque (export STEP, contrôles de fabrication).
    pub thickness: f64,
    /// Zone sans perforation le long du bord.
    pub margin: f64,
    /// Contour libre (polygone dans `[0, width] × [0, height]`), pour `Outline::Custom`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub custom: Vec<Vec2>,
    /// Zone perforée, en plus de la marge (toute la plaque par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub zone: Zone,
}

/// Zone où les perforations sont permises, dans la plaque.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Zone {
    /// Toute la plaque, moins la marge.
    #[default]
    Plate,
    Circle {
        center: Vec2,
        diameter: f64,
    },
    Rectangle {
        center: Vec2,
        width: f64,
        height: f64,
        #[serde(default)]
        corner: f64,
    },
}

/// Trou de fixation (découpé) ou zone réservée (pleine), et sa garde :
/// aucune perforation à moins de `clearance` mm.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feature {
    pub id: u32,
    pub shape: FeatureShape,
    /// Découpé (trou de fixation, passage) ou laissé plein (zone réservée).
    #[serde(default)]
    pub cut: bool,
    #[serde(default)]
    pub clearance: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FeatureShape {
    Circle {
        center: Vec2,
        diameter: f64,
    },
    Rectangle {
        center: Vec2,
        width: f64,
        height: f64,
        #[serde(default)]
        corner: f64,
    },
    Curve(Curve),
}

impl Default for Plate {
    fn default() -> Self {
        Self {
            outline: Outline::Rectangle,
            width: 200.0,
            height: 150.0,
            corner_radius: 6.0,
            thickness: 3.0,
            margin: 6.0,
            custom: Vec::new(),
            zone: Zone::Plate,
        }
    }
}

impl Plate {
    /// Dimensions de la boîte englobante (origine en bas à gauche).
    pub fn extent(&self) -> Vec2 {
        match self.outline {
            Outline::Circle => Vec2::new(self.width, self.width),
            _ => Vec2::new(self.width, self.height),
        }
    }

    pub fn center(&self) -> Vec2 {
        self.extent() * 0.5
    }
}

// ---------------------------------------------------------------------------
// Disposition

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum Layout {
    Grid(Grid),
    Random(Random),
    Spiral(Spiral),
    Concentric(Concentric),
    Fibonacci(Fibonacci),
    CrossHatch(CrossHatch),
    Path(PathLayout),
    Voronoi(Voronoi),
    Flow(Flow),
    Script(ScriptLayout),
    Mesh(Mesh),
    Polar(Polar),
    Turing(Turing),
    Veins(Veins),
    Truchet(Truchet),
    Contour(ContourLayout),
}

impl Layout {
    /// Mode de pas des dispositions qui posent des formes (R-031) ; `None`
    /// pour celles qui règlent elles-mêmes leur nervure (Voronoï, lignes
    /// fluides, maillage) et pour le script. Une nouvelle disposition qui
    /// pose des formes ajoute un champ `pitch_link` et une branche ici.
    pub fn pitch_link(&self) -> Option<&PitchLink> {
        match self {
            Layout::Grid(l) => Some(&l.pitch_link),
            Layout::Random(l) => Some(&l.pitch_link),
            Layout::Spiral(l) => Some(&l.pitch_link),
            Layout::Concentric(l) => Some(&l.pitch_link),
            Layout::Fibonacci(l) => Some(&l.pitch_link),
            Layout::CrossHatch(l) => Some(&l.pitch_link),
            Layout::Path(l) => Some(&l.pitch_link),
            Layout::Polar(l) => Some(&l.pitch_link),
            Layout::Contour(l) => Some(&l.pitch_link),
            Layout::Voronoi(_)
            | Layout::Flow(_)
            | Layout::Script(_)
            | Layout::Mesh(_)
            | Layout::Turing(_)
            | Layout::Veins(_)
            | Layout::Truchet(_) => None,
        }
    }

    pub fn pitch_link_mut(&mut self) -> Option<&mut PitchLink> {
        match self {
            Layout::Grid(l) => Some(&mut l.pitch_link),
            Layout::Random(l) => Some(&mut l.pitch_link),
            Layout::Spiral(l) => Some(&mut l.pitch_link),
            Layout::Concentric(l) => Some(&mut l.pitch_link),
            Layout::Fibonacci(l) => Some(&mut l.pitch_link),
            Layout::CrossHatch(l) => Some(&mut l.pitch_link),
            Layout::Path(l) => Some(&mut l.pitch_link),
            Layout::Polar(l) => Some(&mut l.pitch_link),
            Layout::Contour(l) => Some(&mut l.pitch_link),
            Layout::Voronoi(_)
            | Layout::Flow(_)
            | Layout::Script(_)
            | Layout::Mesh(_)
            | Layout::Turing(_)
            | Layout::Veins(_)
            | Layout::Truchet(_) => None,
        }
    }

    /// Pas lié à la taille (mode Proportionnel ou Écart constant), s'il l'est.
    pub fn linked_pitch(&self) -> Option<&PitchLink> {
        self.pitch_link().filter(|l| l.is_linked())
    }

    /// Valeur de base du canal Espacement, pour les dispositions qui le
    /// suivent (aléatoire, spirale, concentrique, Fibonacci, chemin, le
    /// long du contour).
    pub fn base_spacing(&self) -> Option<f64> {
        match self {
            Layout::Grid(_) | Layout::CrossHatch(_) => None,
            Layout::Random(l) => Some(l.spacing),
            Layout::Spiral(l) => Some(l.spacing),
            Layout::Concentric(l) => Some(l.spacing),
            Layout::Fibonacci(l) => Some(l.spacing),
            Layout::Path(l) => Some(l.spacing),
            Layout::Contour(l) => Some(l.spacing),
            Layout::Voronoi(l) => Some(l.spacing),
            Layout::Flow(l) => Some(l.spacing),
            Layout::Polar(l) => Some(l.pitch),
            Layout::Turing(l) => Some(l.scale),
            Layout::Veins(l) => Some(l.spacing),
            Layout::Script(_) | Layout::Mesh(_) | Layout::Truchet(_) => None,
        }
    }

    /// La disposition donne-t-elle elle-même la forme des perforations
    /// (cellules de Voronoï ou du maillage, rubans des lignes fluides,
    /// contours du labyrinthe de Turing, arborescences des nervures, fentes
    /// des tuiles de Truchet) ? Le canal Taille y règle alors la nervure, la
    /// largeur du ruban, des branches ou des fentes, ou le taux d'ouverture
    /// local.
    pub fn shapes_holes(&self) -> bool {
        matches!(
            self,
            Layout::Voronoi(_)
                | Layout::Flow(_)
                | Layout::Mesh(_)
                | Layout::Turing(_)
                | Layout::Veins(_)
                | Layout::Truchet(_)
        )
    }

    /// Valeur de base du canal Taille : nervure (Voronoï, maillage), largeur
    /// du ruban (lignes fluides), taux d'ouverture en % (labyrinthe de
    /// Turing), largeur au tronc (nervures), largeur des fentes (Truchet),
    /// sinon taille de la forme.
    pub fn base_size(&self, shape: &Shape) -> f64 {
        match self {
            Layout::Voronoi(l) => l.rib,
            Layout::Mesh(l) => l.rib,
            Layout::Flow(l) => l.width,
            Layout::Turing(l) => l.open,
            Layout::Veins(l) => l.trunk,
            Layout::Truchet(l) => l.width,
            _ => shape.size,
        }
    }
}

impl Default for Layout {
    fn default() -> Self {
        Layout::Grid(Grid::default())
    }
}

/// Mode de pas d'une disposition qui pose des formes (R-031).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitchMode {
    /// Pas et espacements en mm, réglés dans la disposition.
    #[default]
    Free,
    /// Pas = facteur × taille de référence.
    Proportional,
    /// Pas = taille de référence + écart : nervure constante.
    Gap,
}

/// Pas lié à la taille des perforations. La taille de référence est le
/// diamètre du cercle circonscrit à la forme, centré sur son point de pose
/// (ADR-0014). Deux valeurs par mode : « le long » (pas X de la grille, pas
/// le long d'une rangée des hachures, espacement le long d'une spirale, d'un
/// anneau ou d'un chemin, espacement de l'aléatoire, de Fibonacci, écart
/// entre anneaux des rayons) et « entre » les lignes (pas Y de la grille
/// carrée ou décalée, pas des rangées des hachures, écart entre spires
/// d'Archimède, entre anneaux concentriques, entre rangées d'un chemin).
/// Les distances « le long » des dispositions qui suivent le canal
/// Espacement prennent la taille locale (canal Taille au point) ; les
/// autres, la taille de base. Dans les deux modes liés, le canal Espacement
/// est inactif.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PitchLink {
    pub mode: PitchMode,
    /// Facteur le long (Proportionnel), > 0.
    pub factor: f64,
    /// Facteur entre les lignes (Proportionnel), > 0.
    pub factor_across: f64,
    /// Écart le long (Écart constant, mm), ≥ 0.
    pub gap: f64,
    /// Écart entre les lignes (Écart constant, mm), ≥ 0.
    pub gap_across: f64,
}

impl Default for PitchLink {
    fn default() -> Self {
        Self {
            mode: PitchMode::Free,
            factor: 1.5,
            factor_across: 1.5,
            gap: 1.5,
            gap_across: 1.5,
        }
    }
}

impl PitchLink {
    pub fn is_linked(&self) -> bool {
        self.mode != PitchMode::Free
    }

    /// Pas le long pour une taille de référence `d` (mode lié).
    pub fn along(&self, d: f64) -> f64 {
        match self.mode {
            PitchMode::Proportional => self.factor * d,
            PitchMode::Gap | PitchMode::Free => d + self.gap,
        }
    }

    /// Pas entre les lignes pour une taille de référence `d` (mode lié).
    pub fn across(&self, d: f64) -> f64 {
        match self.mode {
            PitchMode::Proportional => self.factor_across * d,
            PitchMode::Gap | PitchMode::Free => d + self.gap_across,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridPattern {
    /// Rangées et colonnes alignées.
    Square,
    /// Rangées décalées d'un demi-pas, pas vertical = pas × √3 / 2 (60°).
    Hexagonal,
    /// Rangées décalées d'un demi-pas, pas vertical libre.
    Staggered,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grid {
    pub pattern: GridPattern,
    /// Entraxe horizontal (mm).
    pub pitch_x: f64,
    /// Entraxe vertical (mm), ignoré en hexagonal.
    pub pitch_y: f64,
    /// Rotation de la grille (degrés).
    pub angle: f64,
    /// Décalage de la grille par rapport au centre de la plaque (mm).
    pub offset_x: f64,
    pub offset_y: f64,
    /// Rotation ajoutée aux formes à chaque rangée / colonne (degrés).
    pub row_twist: f64,
    pub col_twist: f64,
    /// Alternance une case sur deux (rotation et décalage), absente par défaut.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternate: Option<Alternate>,
    /// Ondulation des rangées ou des colonnes, absente par défaut.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wave: Option<GridWave>,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
}

/// Lignes de la grille qui ondulent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WaveAxis {
    /// Chaque rangée suit une sinusoïde (déplacement selon Y de la grille).
    #[default]
    Rows,
    /// Chaque colonne suit une sinusoïde (déplacement selon X de la grille).
    Columns,
}

/// Ondulation de la grille, dans le repère de la grille tournée : la ligne
/// d'indice `n` (compté depuis la ligne centrale) suit
/// `amplitude · sin(2π · t / longueur d'onde + n · déphasage)`, `t` étant
/// la position le long de la ligne depuis la case centrale.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GridWave {
    #[serde(default)]
    pub axis: WaveAxis,
    /// Amplitude (mm), crête à l'axe.
    #[serde(default = "two")]
    pub amplitude: f64,
    /// Longueur d'onde (mm).
    #[serde(default = "forty")]
    pub wavelength: f64,
    /// Déphasage d'une ligne à la suivante (degrés) : 180 met deux lignes
    /// voisines en opposition.
    #[serde(default)]
    pub phase: f64,
    /// Pas mesuré le long de la vague (sinon projeté sur l'axe de la ligne).
    #[serde(default = "yes")]
    pub along: bool,
    /// Formes orientées selon la tangente de la vague.
    #[serde(default = "yes")]
    pub orient: bool,
}

impl Default for GridWave {
    fn default() -> Self {
        Self {
            axis: WaveAxis::Rows,
            amplitude: 2.0,
            wavelength: 40.0,
            phase: 0.0,
            along: true,
            orient: true,
        }
    }
}

/// Cases de la grille qui alternent.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlternateMode {
    /// Une case sur deux, en damier (rangée + colonne impaire).
    #[default]
    Checker,
    /// Une rangée sur deux.
    Rows,
    /// Une colonne sur deux.
    Columns,
}

/// Alternance de la grille : les cases concernées (indice impair, compté
/// depuis la case centrale, dans le repère de la grille tournée) tournent de
/// `rotation` en plus de la rotation de base, des torsions et du canal Angle,
/// et sont décalées de (`offset_x`, `offset_y`) dans le repère de la grille.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Alternate {
    #[serde(default)]
    pub mode: AlternateMode,
    /// Rotation alternée (degrés) : 90 pour une vannerie de fentes, 180 pour
    /// des triangles.
    #[serde(default = "ninety")]
    pub rotation: f64,
    /// Décalage alterné (mm), dans le repère de la grille.
    #[serde(default)]
    pub offset_x: f64,
    #[serde(default)]
    pub offset_y: f64,
}

impl Default for Alternate {
    fn default() -> Self {
        Self {
            mode: AlternateMode::Checker,
            rotation: 90.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

impl Default for Grid {
    fn default() -> Self {
        Self {
            pattern: GridPattern::Hexagonal,
            pitch_x: 8.0,
            pitch_y: 8.0,
            angle: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            row_twist: 0.0,
            col_twist: 0.0,
            alternate: None,
            wave: None,
            pitch_link: PitchLink::default(),
        }
    }
}

/// Distribution aléatoire sans collision (Poisson-disc), densité suivant le
/// canal Espacement, reproductible par sa graine.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Random {
    /// Distance minimale entre deux centres (mm), valeur de base du canal Espacement.
    pub spacing: f64,
    pub seed: u64,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
}

impl Default for Random {
    fn default() -> Self {
        Self {
            spacing: 8.0,
            seed: 1,
            pitch_link: PitchLink::default(),
        }
    }
}

/// Type de spirale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpiralKind {
    /// `r = départ + pas · θ / 2π` : écart constant entre les spires.
    #[default]
    Archimedean,
    /// `r = départ · (1 + croissance)^(θ / 2π)` : la spirale s'ouvre de plus
    /// en plus vite.
    Logarithmic,
}

/// Espacement des perforations le long de la spirale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpiralSpacing {
    /// Le canal Espacement tel quel.
    #[default]
    Constant,
    /// Le canal Espacement multiplié par `rayon / départ` : motif
    /// autosimilaire (l'espacement vaut la base au rayon de départ).
    Proportional,
}

/// Spirale continue depuis le centre, d'Archimède ou logarithmique.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spiral {
    #[serde(skip_serializing_if = "is_default")]
    pub kind: SpiralKind,
    /// Écart entre deux spires (mm), spirale d'Archimède.
    pub pitch: f64,
    /// Croissance du rayon par tour (0,5 = 50 %), spirale logarithmique.
    #[serde(skip_serializing_if = "is_half")]
    pub growth: f64,
    /// Espacement le long de la spirale (mm), base du canal Espacement.
    pub spacing: f64,
    #[serde(skip_serializing_if = "is_default")]
    pub spacing_mode: SpiralSpacing,
    /// Rayon de départ (mm).
    pub start: f64,
    pub clockwise: bool,
    pub offset_x: f64,
    pub offset_y: f64,
    /// Formes orientées selon la tangente.
    pub orient: bool,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
}

impl Default for Spiral {
    fn default() -> Self {
        Self {
            kind: SpiralKind::Archimedean,
            pitch: 8.0,
            growth: 0.5,
            spacing: 8.0,
            spacing_mode: SpiralSpacing::Constant,
            start: 0.0,
            clockwise: false,
            offset_x: 0.0,
            offset_y: 0.0,
            orient: true,
            pitch_link: PitchLink::default(),
        }
    }
}

/// Anneaux concentriques.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Concentric {
    /// Écart entre deux anneaux (mm).
    pub pitch: f64,
    /// Espacement le long d'un anneau (mm), base du canal Espacement.
    pub spacing: f64,
    /// Rayon du premier anneau (mm) ; 0 place une perforation au centre.
    pub start: f64,
    /// Rotation ajoutée à chaque anneau (degrés).
    pub phase: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    /// Formes orientées selon l'anneau.
    pub orient: bool,
    /// Anneaux polygonaux (absents : cercles).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub polygon: Option<RingPolygon>,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
}

/// Anneaux polygonaux réguliers : le rayon d'un anneau est son apothème
/// (le pas se mesure entre côtés parallèles). Rotation nulle : un côté à
/// plat en bas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RingPolygon {
    /// Nombre de côtés (3 à 12).
    #[serde(default = "six")]
    pub sides: u32,
    /// Rotation du polygone (degrés), avant la rotation par anneau.
    #[serde(default)]
    pub rotation: f64,
    /// Une perforation sur chaque sommet, les autres réparties sur chaque
    /// côté (sinon réparties sur tout le périmètre).
    #[serde(default = "yes")]
    pub vertices: bool,
}

impl Default for RingPolygon {
    fn default() -> Self {
        Self {
            sides: 6,
            rotation: 0.0,
            vertices: true,
        }
    }
}

impl Default for Concentric {
    fn default() -> Self {
        Self {
            pitch: 8.0,
            spacing: 8.0,
            start: 0.0,
            phase: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            orient: true,
            polygon: None,
            pitch_link: PitchLink::default(),
        }
    }
}

/// Phyllotaxie (spirale de Fibonacci) : chaque point tourne de l'angle de
/// divergence, son rayon suit l'aire occupée par les précédents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fibonacci {
    /// Espacement moyen entre voisins (mm), base du canal Espacement.
    pub spacing: f64,
    /// Angle de divergence (degrés), l'angle d'or par défaut.
    pub divergence: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    /// Formes orientées vers le centre.
    pub orient: bool,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
}

pub const GOLDEN_ANGLE_DEG: f64 = 137.507_764_050_037_85;

impl Default for Fibonacci {
    fn default() -> Self {
        Self {
            spacing: 8.0,
            divergence: GOLDEN_ANGLE_DEG,
            offset_x: 0.0,
            offset_y: 0.0,
            orient: false,
            pitch_link: PitchLink::default(),
        }
    }
}

/// Hachures croisées : treillis de deux familles de rangées qui se croisent
/// à `cross` ; une forme au milieu de chaque arête du treillis, orientée selon
/// sa rangée, la matière restant aux croisements.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CrossHatch {
    /// Pas entre deux rangées de la première famille, mesuré le long de la seconde (mm).
    pub line_spacing: f64,
    /// Pas le long d'une rangée de la première famille (mm).
    pub step: f64,
    /// Direction de la première famille (degrés).
    pub angle: f64,
    /// Angle entre les deux familles (degrés).
    pub cross: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
}

impl Default for CrossHatch {
    fn default() -> Self {
        Self {
            line_spacing: 10.0,
            step: 10.0,
            angle: 45.0,
            cross: 90.0,
            offset_x: 0.0,
            offset_y: 0.0,
            pitch_link: PitchLink::default(),
        }
    }
}

/// Répétition le long de tracés dessinés sur la plaque.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PathLayout {
    pub paths: Vec<Curve>,
    /// Espacement le long du tracé (mm), base du canal Espacement.
    pub spacing: f64,
    /// Nombre de rangées parallèles, centrées sur le tracé.
    pub rows: u32,
    /// Écart entre rangées (mm).
    pub row_gap: f64,
    /// Formes orientées selon le tracé.
    pub orient: bool,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
    /// Source des tracés (R-036) : tracés dessinés (`paths`, par défaut),
    /// ou courbes d'un générateur guilloché, le sien ou celui d'un calque
    /// de gravure. Avec une source guillochée, `paths` est gardé (retour
    /// aux tracés dessinés) mais ignoré.
    #[serde(skip_serializing_if = "is_default")]
    pub source: PathSource,
}

/// Source des tracés d'une disposition Chemin (R-036, ADR-0024).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PathSource {
    /// Tracés dessinés (`PathLayout::paths`).
    #[default]
    Drawn,
    /// Générateur guilloché propre au Chemin.
    Guilloche(GuillocheSource),
    /// Courbes du générateur d'un calque de gravure (`layer` : son
    /// identifiant) : elles en suivent les réglages, le masque, le centre
    /// et la modulation par les contrôleurs.
    Layer { layer: u32 },
}

/// Générateur guilloché propre à un Chemin : générateur, masque et centre,
/// comme ceux d'un calque de gravure (sans garde ni outil : les courbes
/// sont prises avant l'évitement des perforations).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GuillocheSource {
    pub generator: Generator,
    pub mask: EngraveMask,
    /// Centre du générateur ; absent : centre du masque.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center: Option<Vec2>,
}

impl Default for GuillocheSource {
    /// Rosette à l'échelle des perforations : six lobes, anneaux à 8 mm.
    fn default() -> Self {
        Self {
            generator: Generator::Rosette(Rosette {
                lobes: 6,
                radius: 10.0,
                spacing: 8.0,
                amplitude: 1.5,
                ..Rosette::default()
            }),
            mask: EngraveMask::Zone,
            center: None,
        }
    }
}

impl GuillocheSource {
    /// Calque de gravure équivalent (identifiant 0, ne suit aucun
    /// contrôleur) : mêmes générateur, masque et centre.
    pub fn layer(&self) -> EngraveLayer {
        EngraveLayer {
            id: 0,
            generator: self.generator.clone(),
            mask: self.mask.clone(),
            center: self.center,
            ..EngraveLayer::default()
        }
    }
}

/// Le long du contour (R-024) : rangées parallèles au contour de la zone
/// utile (plaque réduite de la marge, ∩ zone perforée), obtenues par
/// décalages successifs vers l'intérieur ; la rangée `k` est à
/// `retrait + k · pas` du contour (coins rentrants arrondis, comme un
/// décalage d'outil). Une rangée qui se scinde donne une rangée par boucle ;
/// les perforations sont réparties régulièrement sur chaque boucle fermée
/// (ADR-0018).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ContourLayout {
    /// Pas entre deux rangées (mm).
    pub pitch: f64,
    /// Espacement le long d'une rangée (mm), base du canal Espacement.
    pub spacing: f64,
    /// Retrait de la première rangée depuis le contour (mm) ; absent : un
    /// demi-pas (la première rangée de trous entiers tient dans la zone).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    /// Nombre maximal de rangées ; 0 : jusqu'au remplissage.
    pub rows: u32,
    /// Une rangée sur deux décalée d'un demi-espacement.
    pub stagger: bool,
    /// Formes orientées selon la rangée.
    pub orient: bool,
    /// Les rangées font aussi le tour des trous de fixation et des zones
    /// réservées (avec leur garde).
    pub around_features: bool,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
}

impl Default for ContourLayout {
    fn default() -> Self {
        Self {
            pitch: 8.0,
            spacing: 8.0,
            start: None,
            rows: 0,
            stagger: false,
            orient: true,
            around_features: false,
            pitch_link: PitchLink::default(),
        }
    }
}

impl ContourLayout {
    /// Retrait de la première rangée (mm) : réglé, ou un demi-pas.
    pub fn first(&self) -> f64 {
        self.start.unwrap_or(self.pitch / 2.0)
    }
}

/// Voronoï : cellules autour de germes Poisson-disc (densité du canal
/// Espacement), régularisées par une relaxation de Lloyd pondérée ; chaque
/// cellule est réduite de la demi-nervure et arrondie de `fillet`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Voronoi {
    /// Taille moyenne des cellules (mm), base du canal Espacement.
    pub spacing: f64,
    /// Itérations de la relaxation de Lloyd (0 : cellules brutes).
    pub relax: u32,
    pub seed: u64,
    /// Nervure entre deux cellules (mm), base du canal Taille.
    pub rib: f64,
    /// Rayon des congés aux sommets (mm).
    pub fillet: f64,
    /// Étirement des cellules (1 à 5) : les cellules sont calculées dans un
    /// espace comprimé de ce facteur le long de `stretch_angle`, puis
    /// ramenées sur la plaque ; 1 : cellules d'origine (R-026).
    #[serde(skip_serializing_if = "is_one")]
    pub stretch: f64,
    /// Direction de l'étirement (degrés).
    #[serde(skip_serializing_if = "is_zero")]
    pub stretch_angle: f64,
}

impl Default for Voronoi {
    fn default() -> Self {
        Self {
            spacing: 10.0,
            relax: 3,
            seed: 1,
            rib: 1.5,
            fillet: 1.0,
            stretch: 1.0,
            stretch_angle: 0.0,
        }
    }
}

/// Cellule du maillage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeshCell {
    /// Nid d'abeille : hexagones, côtés plats à gauche et à droite (rangées
    /// horizontales, comme la grille hexagonale).
    #[default]
    Hexagon,
    Square,
    /// Triangles équilatéraux alternés (pointe en haut, pointe en bas).
    Triangle,
    /// Losanges, grande diagonale horizontale, angle aigu `acute`.
    Rhombus,
}

/// Maillage : réseau régulier de cellules dont la perforation est la
/// cellule réduite d'une demi-nervure de chaque côté et arrondie du congé.
/// Le pas est le diamètre du cercle inscrit dans la cellule, nervure
/// comprise : à congé nul, le taux d'ouverture vaut `((pas − nervure) / pas)²`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mesh {
    pub cell: MeshCell,
    /// Diamètre du cercle inscrit dans la cellule, nervure comprise (mm) :
    /// entraxe de deux cellules voisines pour l'hexagone et le carré.
    pub pitch: f64,
    /// Nervure entre deux cellules (mm), base du canal Taille.
    pub rib: f64,
    /// Rayon des congés (mm) ; le canal Forme le mène jusqu'au cercle inscrit.
    pub fillet: f64,
    /// Rotation du réseau (degrés).
    pub angle: f64,
    /// Angle aigu du losange (degrés, 30 à 90).
    pub acute: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl Default for Mesh {
    fn default() -> Self {
        Self {
            cell: MeshCell::Hexagon,
            pitch: 10.0,
            rib: 1.5,
            fillet: 0.5,
            angle: 0.0,
            acute: 60.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

/// Préréglage du labyrinthe de Turing : jeu de coefficients de la
/// réaction-diffusion de Gray-Scott (ADR-0015, `turing::coefficients`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TuringPreset {
    /// Labyrinthe isotrope.
    #[default]
    Labyrinth,
    /// Empreinte digitale : bandes orientées par le canal Angle, avec
    /// fourches et terminaisons.
    Fingerprint,
    /// Taches rondes.
    Spots,
    /// Bandes parallèles, peu de défauts, orientées par le canal Angle.
    Stripes,
}

/// Labyrinthe de Turing : réaction-diffusion de Gray-Scott sur la zone
/// perforable ; le champ est seuillé au taux d'ouverture visé et ses
/// contours, lissés, deviennent les perforations (ADR-0015).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Turing {
    pub preset: TuringPreset,
    /// Échelle (mm) : largeur d'une bande (perforation ou nervure) à 50 %
    /// d'ouverture, diamètre d'une tache ; base du canal Espacement.
    pub scale: f64,
    /// Taux d'ouverture visé (%, dans ]0, 100[), base du canal Taille.
    pub open: f64,
    /// Lissage des contours (0 à 1) : flou du champ avant le seuil.
    pub smoothing: f64,
    /// Direction des bandes (degrés), base du canal Angle (préréglages
    /// Empreinte et Bandes).
    pub angle: f64,
    pub seed: u64,
}

impl Default for Turing {
    fn default() -> Self {
        Self {
            preset: TuringPreset::Labyrinth,
            scale: 4.0,
            open: 40.0,
            smoothing: 0.3,
            angle: 0.0,
            seed: 1,
        }
    }
}

/// Racines des nervures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VeinRoots {
    /// Points posés sur le canevas (`points`) ; sans point, une racine au
    /// milieu du bas de la zone utile.
    #[default]
    Points,
    /// Racines réparties le long du bas de la zone utile.
    Bottom,
}

/// Nervures de feuille : arborescences calculées par colonisation de
/// l'espace depuis des racines, tracées en fentes effilées ; une découpe
/// par racine, sans îlot (ADR-0016).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Veins {
    pub roots: VeinRoots,
    /// Racines posées (mode `points`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Vec2>,
    /// Écart entre branches voisines (mm, d'axe à axe) : rayon des
    /// attracteurs, base du canal Espacement.
    pub spacing: f64,
    /// Couverture (%, dans ]0, 100]) : part des attracteurs gardés.
    pub coverage: f64,
    /// Profondeur de ramification maximale (0 : branches sans ramification).
    pub depth: u32,
    /// Largeur au tronc (mm), base du canal Taille.
    pub trunk: f64,
    /// Largeur aux pointes (mm).
    pub tip: f64,
    /// Lissage des branches (0 à 1).
    pub smoothing: f64,
    /// Direction de croissance privilégiée (degrés), base du canal Angle.
    pub angle: f64,
    /// Force de la direction privilégiée (0 à 1).
    pub bias: f64,
    pub seed: u64,
}

impl Default for Veins {
    fn default() -> Self {
        Self {
            roots: VeinRoots::Points,
            points: Vec::new(),
            spacing: 6.0,
            coverage: 80.0,
            depth: 6,
            trunk: 3.5,
            tip: 1.0,
            smoothing: 0.5,
            angle: 90.0,
            bias: 0.2,
            seed: 1,
        }
    }
}

/// Tuile de Truchet : deux quarts de cercle ou une diagonale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TruchetTile {
    /// Deux quarts de cercle centrés sur deux coins opposés (classique).
    #[default]
    Arcs,
    /// Une fente droite le long d'une diagonale.
    Diagonals,
}

/// Tuiles de Truchet (R-023) : réseau de tuiles carrées, chacune porte deux
/// fentes en quart de cercle (ou une fente diagonale) dans l'une de ses deux
/// orientations. Orientation A : arcs centrés sur les coins bas gauche et
/// haut droit (diagonale de haut gauche à bas droit) ; orientation B : la
/// tuile tournée d'un quart de tour. Chaque fente s'arrête à `bridge / 2`
/// du bord de sa tuile : deux fentes de tuiles voisines restent séparées
/// d'au moins `bridge`, sans boucle fermée, donc sans îlot (ADR-0017).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Truchet {
    pub tile: TruchetTile,
    /// Côté d'une tuile (mm).
    pub side: f64,
    /// Largeur des fentes (mm), base du canal Taille.
    pub width: f64,
    /// Pont (mm) : écart laissé entre les fentes de deux tuiles voisines,
    /// la moitié de chaque côté du bord commun.
    pub bridge: f64,
    /// Part des tuiles dans l'orientation B (0 à 1), tirées au hasard selon
    /// la graine ; sans effet quand le canal Forme est piloté.
    pub proportion: f64,
    pub seed: u64,
    /// Rotation du réseau (degrés).
    pub angle: f64,
    pub offset_x: f64,
    pub offset_y: f64,
}

impl Default for Truchet {
    fn default() -> Self {
        Self {
            tile: TruchetTile::Arcs,
            side: 12.0,
            width: 2.0,
            bridge: 1.5,
            proportion: 0.5,
            seed: 1,
            angle: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

/// Nombre de perforations par anneau de la disposition Rayons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolarCount {
    /// Le même nombre sur chaque anneau.
    #[default]
    Fixed,
    /// Le nombre double dès que l'écart le long de l'anneau dépasse le
    /// double de l'écart au premier anneau.
    Doubling,
}

/// Orientation des formes de la disposition Rayons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolarOrient {
    /// Les formes gardent la rotation de la forme.
    None,
    /// L'axe de la forme suit le rayon.
    #[default]
    Radial,
    /// L'axe de la forme suit l'anneau.
    Tangential,
}

/// Rayons (réseau polaire) : anneaux concentriques dont les perforations
/// tombent sur des rayons communs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Polar {
    /// Nombre de rayons au premier anneau (2 à 360).
    pub spokes: u32,
    pub count: PolarCount,
    /// Écart entre deux anneaux (mm), base du canal Espacement.
    pub pitch: f64,
    /// Rayon du premier anneau (mm) ; 0 place une perforation au centre.
    pub start: f64,
    /// Rotation ajoutée à chaque anneau (degrés) : rayons courbes.
    pub twist: f64,
    pub orient: PolarOrient,
    pub offset_x: f64,
    pub offset_y: f64,
    /// Pas lié à la taille des perforations (libre par défaut).
    #[serde(skip_serializing_if = "is_default")]
    pub pitch_link: PitchLink,
}

impl Default for Polar {
    fn default() -> Self {
        Self {
            spokes: 12,
            count: PolarCount::Doubling,
            pitch: 8.0,
            start: 0.0,
            twist: 0.0,
            orient: PolarOrient::Radial,
            offset_x: 0.0,
            offset_y: 0.0,
            pitch_link: PitchLink::default(),
        }
    }
}

/// Disposition scriptée : un script Rhai place les germes et déclare ses
/// curseurs (voir `script`) ; `params` garde la valeur de chaque curseur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScriptLayout {
    pub source: String,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub params: std::collections::BTreeMap<String, f64>,
    pub seed: u64,
}

impl Default for ScriptLayout {
    fn default() -> Self {
        Self {
            source: crate::script::EXAMPLE.to_string(),
            params: Default::default(),
            seed: 1,
        }
    }
}

/// Extrémités d'un ruban de ligne fluide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowEnds {
    #[default]
    Round,
    Flat,
}

/// Lignes fluides : rubans qui suivent un champ de directions (angle de
/// base + canal Angle), espacés selon le canal Espacement, de largeur
/// donnée par le canal Taille.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flow {
    /// Écart entre deux lignes (mm), base du canal Espacement.
    pub spacing: f64,
    /// Direction de base des lignes (degrés), base du canal Angle.
    pub angle: f64,
    /// Largeur des rubans (mm), base du canal Taille.
    pub width: f64,
    pub ends: FlowEnds,
    /// Turbulence : bruit ajouté à la direction (R-025).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turbulence: Option<FlowTurbulence>,
    /// Ondulation : variation sinusoïdale de la direction le long des lignes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wave: Option<FlowWave>,
    /// Direction autour d'un centre (tourbillon, spirale) au lieu de
    /// l'angle de base.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub swirl: Option<FlowSwirl>,
    /// Semis complet : des lignes partent aussi des zones restées vides
    /// (absent des projets antérieurs à la v1.3 : semis sur la transverse
    /// seulement).
    #[serde(skip_serializing_if = "is_false")]
    pub fill: bool,
}

impl Default for Flow {
    fn default() -> Self {
        Self {
            spacing: 8.0,
            angle: 0.0,
            width: 3.0,
            ends: FlowEnds::Round,
            turbulence: None,
            wave: None,
            swirl: None,
            fill: false,
        }
    }
}

impl Flow {
    /// Lignes tracées selon les règles d'origine (v0.5 à v1.2) : aucun
    /// réglage de la v1.3. Sinon, écart entre rubans d'au moins la nervure
    /// minimale et ligne qui ne se recoupe pas (ADR-0009).
    pub fn legacy(&self) -> bool {
        !self.fill && self.turbulence.is_none() && self.wave.is_none() && self.swirl.is_none()
    }
}

/// Turbulence des lignes fluides : le bruit du contrôleur Bruit (deux
/// octaves) tourne la direction de ± `amplitude`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowTurbulence {
    /// Écart maximal de direction (degrés, 0 à 90).
    #[serde(default = "thirty")]
    pub amplitude: f64,
    /// Taille des motifs du bruit (mm).
    #[serde(default = "forty")]
    pub scale: f64,
    #[serde(default = "one_u64")]
    pub seed: u64,
}

impl Default for FlowTurbulence {
    fn default() -> Self {
        Self {
            amplitude: 30.0,
            scale: 40.0,
            seed: 1,
        }
    }
}

/// Ondulation des lignes fluides : `amplitude · sin(2π · t / longueur
/// d'onde)` ajouté à la direction, `t` étant la position le long de la
/// direction de base (ou l'angle autour du centre).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowWave {
    /// Écart maximal de direction (degrés, 0 à 90).
    #[serde(default = "thirty")]
    pub amplitude: f64,
    /// Longueur d'onde (mm).
    #[serde(default = "forty")]
    pub wavelength: f64,
}

impl Default for FlowWave {
    fn default() -> Self {
        Self {
            amplitude: 30.0,
            wavelength: 40.0,
        }
    }
}

/// Lignes autour d'un centre : direction tangente au cercle centré sur
/// `center` (sens trigonométrique), tournée de `inward` vers le centre.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FlowSwirl {
    pub center: Vec2,
    /// Composante vers le centre (degrés, −90 à 90) : 0 donne des cercles,
    /// une valeur positive une spirale qui rentre, ±90 des rayons.
    #[serde(default)]
    pub inward: f64,
}

impl Default for PathLayout {
    fn default() -> Self {
        Self {
            paths: Vec::new(),
            spacing: 8.0,
            rows: 1,
            row_gap: 8.0,
            orient: true,
            pitch_link: PitchLink::default(),
            source: PathSource::default(),
        }
    }
}

/// Tracé libre : polyligne ouverte ou fermée, avec un congé optionnel à
/// chaque nœud (contrôleur Courbe, disposition Chemin).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    pub points: Vec<Vec2>,
    #[serde(default)]
    pub closed: bool,
    /// Rayon de congé à chaque nœud (vide : aucun congé).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fillets: Vec<f64>,
}

impl Curve {
    pub fn fillet(&self, i: usize) -> f64 {
        self.fillets.get(i).copied().unwrap_or(0.0)
    }
}

// ---------------------------------------------------------------------------
// Forme des perforations

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shape {
    pub kind: ShapeKind,
    /// Dimension de référence (mm) : diamètre (cercle, polygone, étoile),
    /// largeur (rectangle), longueur (fente). Valeur de base du canal Taille.
    pub size: f64,
    /// Rotation de la forme (degrés). Valeur de base du canal Angle.
    pub rotation: f64,
    /// Forme cible du canal Forme (morphing) : 0 donne `kind`, 1 la cible.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph: Option<Box<ShapeKind>>,
    /// Dispersion aléatoire trou par trou, appliquée après les canaux.
    #[serde(default, skip_serializing_if = "is_default")]
    pub scatter: Scatter,
}

/// Dispersion : variation aléatoire de chaque perforation, tirée trou par
/// trou (attachée à la position de son germe) et reproductible par sa
/// graine. Sans effet sur les cellules de Voronoï et du maillage et sur
/// les rubans des lignes fluides.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scatter {
    /// Variation de taille : ± part de la taille du canal (0,2 = ± 20 %), < 1.
    pub size: f64,
    /// Variation d'angle (± degrés).
    pub angle: f64,
    /// Variation de position, sur chaque axe (± mm).
    pub position: f64,
    pub seed: u64,
}

impl Default for Scatter {
    fn default() -> Self {
        Self {
            size: 0.0,
            angle: 0.0,
            position: 0.0,
            seed: 1,
        }
    }
}

impl Scatter {
    /// Au moins une variation demandée.
    pub fn is_active(&self) -> bool {
        self.size != 0.0 || self.angle != 0.0 || self.position != 0.0
    }
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            kind: ShapeKind::Circle,
            size: 5.0,
            rotation: 0.0,
            morph: None,
            scatter: Scatter::default(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShapeKind {
    #[default]
    Circle,
    /// Hauteur = taille × `aspect` ; `corner` : rayon des coins à la taille de base (mm).
    Rectangle { aspect: f64, corner: f64 },
    /// Polygone régulier inscrit dans le cercle de diamètre `size`, base à plat.
    Polygon { sides: u32 },
    /// Étoile : `points` branches, rayon intérieur = `inner` × rayon extérieur.
    Star { points: u32, inner: f64 },
    /// Fente oblongue : largeur = longueur × `aspect` (0 < aspect ≤ 1).
    Slot { aspect: f64 },
    /// Forme dessinée dans l'atelier de formes.
    Custom(CustomShape),
    /// Anneau interrompu par des ponts (son centre tient) : diamètre
    /// extérieur = taille, largeur de l'anneau = taille × `width`
    /// (0 < width < 0,5), `bridges` ponts (2 à 12) de `bridge` mm à leur
    /// point le plus étroit, quelle que soit la taille. Chaque arc a des
    /// bouts ronds et devient une perforation.
    BridgedRing {
        width: f64,
        bridges: u32,
        bridge: f64,
    },
    /// Losange : largeur = taille, hauteur = taille × `aspect` (pointes
    /// vives) ; `corner` : congé des quatre coins à la taille de base (mm).
    Diamond { aspect: f64, corner: f64 },
    /// Croix : envergure = taille, bras de largeur taille × `arm`
    /// (0 < arm < 1) ; `corner` : congé des coins extérieurs à la taille de
    /// base (mm), coins rentrants vifs.
    Cross { arm: f64, corner: f64 },
    /// Chevron pointé vers +X : envergure (d'une pointe de bras à l'autre)
    /// = taille, `opening` : angle entre les bras (degrés, 0 à 180),
    /// épaisseur des bras = taille × `thickness`, dos coupé droit ;
    /// `corner` : congé des coins extérieurs à la taille de base (mm).
    Chevron {
        opening: f64,
        thickness: f64,
        corner: f64,
    },
    /// Ellipse : largeur = taille, hauteur = taille × `aspect`.
    Ellipse { aspect: f64 },
    /// Feuille (amande) : deux arcs de cercle qui se rejoignent en pointe ;
    /// longueur = taille, largeur = taille × `aspect` (0 < aspect ≤ 1),
    /// pointes arrondies de `tip` mm à la taille de base.
    Leaf { aspect: f64, tip: f64 },
}

impl ShapeKind {
    /// Forme faite de plusieurs pièces (anneau à ponts) : ni source ni
    /// cible du canal Forme.
    pub fn is_multipart(&self) -> bool {
        matches!(self, ShapeKind::BridgedRing { .. })
    }
}

/// Forme dessinée : calques combinés (union, soustraction), dans un repère
/// où 1 = la taille de la forme, centré sur le point de pivot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CustomShape {
    pub layers: Vec<ShapeLayer>,
    /// Point autour duquel la forme tourne et grandit ; posé sur le germe.
    pub pivot: Vec2,
}

impl Default for CustomShape {
    fn default() -> Self {
        Self {
            layers: vec![ShapeLayer::default()],
            pivot: Vec2::ZERO,
        }
    }
}

/// Rôle d'un calque dans la forme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerRole {
    #[default]
    Union,
    Subtract,
}

/// Symétrie d'un calque autour du pivot (copies soudées par union).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Symmetry {
    #[default]
    None,
    /// Miroir par rapport à l'axe vertical, horizontal, ou aux deux.
    Mirror { vertical: bool, horizontal: bool },
    /// `count` copies tournées de 360° / `count`.
    Radial { count: u32 },
}

/// Un calque : contour fermé de nœuds, droits ou courbes de Bézier, avec
/// congés aux coins droits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShapeLayer {
    pub nodes: Vec<ShapeNode>,
    pub role: LayerRole,
    #[serde(skip_serializing_if = "is_default")]
    pub symmetry: Symmetry,
    /// Réponse au canal Taille : 1 suit la taille, 0 garde la taille de base.
    pub response: f64,
}

impl Default for ShapeLayer {
    /// Carré de côté 1 centré sur le pivot.
    fn default() -> Self {
        Self {
            nodes: [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                .into_iter()
                .map(|(x, y)| ShapeNode::at(Vec2::new(x, y)))
                .collect(),
            role: LayerRole::Union,
            symmetry: Symmetry::None,
            response: 1.0,
        }
    }
}

/// Nœud d'un calque. Poignées de Bézier relatives au nœud : `handle_in`
/// règle la courbe qui arrive, `handle_out` celle qui part. Le congé ne
/// s'applique qu'entre deux segments droits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShapeNode {
    pub at: Vec2,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fillet: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle_in: Option<Vec2>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handle_out: Option<Vec2>,
}

impl ShapeNode {
    pub fn at(at: Vec2) -> Self {
        Self {
            at,
            fillet: 0.0,
            handle_in: None,
            handle_out: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Bords et fabrication

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeMode {
    /// Garde un trou si son centre est dans la zone perforable.
    Center,
    /// Garde un trou seulement s'il est entièrement dans la zone perforable.
    Whole,
    /// Coupe les trous au bord de la zone perforable (et des zones réservées).
    Clip,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fabrication {
    /// Taille de référence sous laquelle un trou est retiré (et compté).
    pub min_size: f64,
    /// Nervure (matière entre deux trous) sous laquelle le moteur avertit.
    pub min_bridge: f64,
    /// Angle de dépouille des parois des perforations (degrés, export STEP) :
    /// positif, le trou s'évase vers le dessous ; négatif, il se resserre.
    #[serde(skip_serializing_if = "is_zero")]
    pub draft: f64,
    /// Découpage en dalles de l'export STEP : colonnes, rangées.
    #[serde(skip_serializing_if = "is_single_tile")]
    pub tiles: [u32; 2],
}

impl Default for Fabrication {
    fn default() -> Self {
        Self {
            min_size: 0.5,
            min_bridge: 1.0,
            draft: 0.0,
            tiles: [1, 1],
        }
    }
}

fn is_single_tile(t: &[u32; 2]) -> bool {
    *t == [1, 1]
}

// ---------------------------------------------------------------------------
// Gravure

/// Couche de gravure de la plaque : des calques de traits fins (fraise en
/// V, laser en gravure vectorielle, stylo de traceur), et les réglages
/// communs à tous les calques.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Engraving {
    /// Calques, dans l'ordre de gravure.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<EngraveLayer>,
    /// Vitesse d'avance de l'outil (mm/min), pour le temps estimé.
    pub feed: f64,
    /// Écart toléré en simplifiant les traits (mm).
    pub tolerance: f64,
}

impl Default for Engraving {
    fn default() -> Self {
        Self {
            layers: Vec::new(),
            feed: 1000.0,
            tolerance: 0.005,
        }
    }
}

/// Un calque de gravure : un générateur de traits, un masque, une garde
/// autour des perforations et une épaisseur d'outil.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngraveLayer {
    pub id: u32,
    pub generator: Generator,
    pub mask: EngraveMask,
    /// Calque masqué : ni dessiné, ni exporté, ni mesuré.
    #[serde(skip_serializing_if = "is_true")]
    pub visible: bool,
    /// Distance gardée autour des perforations, des trous de fixation et
    /// des zones réservées (mm).
    pub guard: f64,
    /// Épaisseur du trait (largeur de l'outil, mm) : dessin et export SVG.
    pub tool: f64,
    /// Centre du générateur (rayonnants : centre des cercles, des rayons,
    /// des spirales ; rectilignes : pivot de la rotation et origine des
    /// lignes). Absent : centre du masque (centre du cadran, ou milieu de
    /// la boîte du masque).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center: Option<Vec2>,
    /// Canaux des contrôleurs que suivent les traits (R-035) ; par défaut
    /// aucun : le calque garde ses réglages partout.
    #[serde(skip_serializing_if = "is_default")]
    pub follow: Follow,
    /// Second générateur du mélange (canal Forme) : son ondulation se
    /// mélange à celle du générateur du calque là où un contrôleur de
    /// Forme agit. Même nature de traits (lignes ou anneaux, voir
    /// [`Generator::nature`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<Generator>,
}

impl Default for EngraveLayer {
    fn default() -> Self {
        Self {
            id: 1,
            generator: Generator::default(),
            mask: EngraveMask::Zone,
            visible: true,
            guard: 0.5,
            tool: 0.1,
            center: None,
            follow: Follow::default(),
            blend: None,
        }
    }
}

/// Canaux des contrôleurs que suit un calque de gravure (ADR-0023) :
/// Taille → amplitude des traits (mm), Espacement → écart entre traits
/// (mm), Angle → déphasage (degrés), Forme → mélange avec le second
/// générateur (0 à 1). Les contrôleurs sont ceux de la perforation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Follow {
    #[serde(skip_serializing_if = "is_false")]
    pub size: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub spacing: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub angle: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub morph: bool,
}

impl Follow {
    /// Le calque suit-il le canal `ch` ?
    pub fn channel(&self, ch: Channel) -> bool {
        match ch {
            Channel::Size => self.size,
            Channel::Spacing => self.spacing,
            Channel::Angle => self.angle,
            Channel::Morph => self.morph,
        }
    }

    pub fn any(&self) -> bool {
        self.size || self.spacing || self.angle || self.morph
    }
}

/// Nature des traits d'un générateur : ce qui se module et se mélange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nature {
    /// Familles de lignes y = k·d + U(x) (vagues, clous de Paris).
    Lines,
    /// Familles d'anneaux r = R₀ + k·d + U(θ) (rosette, grain d'orge,
    /// moiré, rose des vents).
    Rings,
    /// Rayons (soleil).
    Rays,
    /// Bras de spirale.
    Arms,
    /// Figure fermée (spirographe).
    Figure,
    /// Tuiles d'un pavage (Truchet) : l'orientation de chaque tuile suit le
    /// canal Forme, rien d'autre ne se module.
    Tiles,
}

/// Générateur de traits d'un calque (formules : ADR-0021 et ADR-0022).
/// Les angles sont en degrés, les longueurs en mm ; θ se compte autour du
/// centre du générateur ([`EngraveLayer::center`] ou centre du masque).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Generator {
    /// Ondes rectilignes : y = k·d + A·sin(2πx / λ + k·α), tournées de
    /// l'angle, autour du centre.
    Waves(Waves),
    /// Cercles qui respirent : r = R₀ + k·d + A·sin(nθ + k·α) (+ seconde
    /// harmonique), amplitude amortie vers le centre.
    Rosette(Rosette),
    /// Grain d'orge : deux familles d'ondes opposées, r = R₀ + k·d ±
    /// A·sin(nθ + k·α).
    Barleycorn(Barleycorn),
    /// Moiré : deux familles de fréquences n et n + s.
    Moire(Moire),
    /// Rose des vents : r = R₀ + k·d + A·|cos(n(θ − rotation))|^p.
    Compass(Compass),
    /// Soleil : N rayons, torsion et ondulation.
    Sunburst(Sunburst),
    /// Spirales d'Archimède ou logarithmiques.
    Spirals(Spirals),
    /// Spirographe : hypotrochoïde ou épitrochoïde de rapport P / Q.
    Spirograph(Spirograph),
    /// Clous de Paris : deux familles de droites croisées.
    Hobnail(Hobnail),
    /// Truchet gravé (R-051) : quarts de cercle (ou diagonales) de tuiles
    /// carrées, raccordés en traits continus.
    Truchet(EngraveTruchet),
}

impl Default for Generator {
    fn default() -> Self {
        Generator::Waves(Waves::default())
    }
}

impl Generator {
    /// Identifiant du générateur (`"waves"`, `"rosette"`…), celui du champ
    /// `type` du fichier.
    pub fn kind(&self) -> &'static str {
        match self {
            Generator::Waves(_) => "waves",
            Generator::Rosette(_) => "rosette",
            Generator::Barleycorn(_) => "barleycorn",
            Generator::Moire(_) => "moire",
            Generator::Compass(_) => "compass",
            Generator::Sunburst(_) => "sunburst",
            Generator::Spirals(_) => "spirals",
            Generator::Spirograph(_) => "spirograph",
            Generator::Hobnail(_) => "hobnail",
            Generator::Truchet(_) => "truchet",
        }
    }

    /// Générateur rayonnant (autour d'un centre) plutôt que rectiligne.
    pub fn is_radial(&self) -> bool {
        !matches!(
            self,
            Generator::Waves(_) | Generator::Hobnail(_) | Generator::Truchet(_)
        )
    }

    /// Nature de ses traits.
    pub fn nature(&self) -> Nature {
        match self {
            Generator::Waves(_) | Generator::Hobnail(_) => Nature::Lines,
            Generator::Rosette(_)
            | Generator::Barleycorn(_)
            | Generator::Moire(_)
            | Generator::Compass(_) => Nature::Rings,
            Generator::Sunburst(_) => Nature::Rays,
            Generator::Spirals(_) => Nature::Arms,
            Generator::Spirograph(_) => Nature::Figure,
            Generator::Truchet(_) => Nature::Tiles,
        }
    }

    /// Canaux des contrôleurs que ce générateur sait suivre : Taille
    /// (amplitude), Espacement (écart), Angle (déphasage), Forme (mélange,
    /// lignes et anneaux seulement). Les clous de Paris n'ont ni amplitude
    /// ni phase ; seuls les lignes et les anneaux ont un écart. Le Truchet
    /// ne suit que la Forme : elle impose l'orientation des tuiles (R-051).
    pub fn follows(&self, ch: Channel) -> bool {
        match (self, ch) {
            (Generator::Truchet(_), ch) => ch == Channel::Morph,
            (Generator::Hobnail(_), Channel::Size | Channel::Angle) => false,
            (Generator::Spirograph(_), Channel::Angle) => false,
            (_, Channel::Spacing | Channel::Morph) => {
                matches!(self.nature(), Nature::Lines | Nature::Rings)
            }
            _ => true,
        }
    }
}

/// Identifiants des générateurs, dans l'ordre d'affichage.
pub const GENERATORS: [&str; 10] = [
    "waves",
    "rosette",
    "barleycorn",
    "moire",
    "compass",
    "sunburst",
    "spirals",
    "spirograph",
    "hobnail",
    "truchet",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waves {
    /// Écart d entre deux lignes (mm).
    pub spacing: f64,
    /// Amplitude A (mm).
    pub amplitude: f64,
    /// Longueur d'onde λ (mm).
    pub wavelength: f64,
    /// Déphasage α ajouté d'une ligne à la suivante (degrés).
    pub phase: f64,
    /// Direction des lignes (degrés, 0 : horizontales).
    pub angle: f64,
    /// Distorsion par un bruit lisse (R-050) ; absente ou d'intensité
    /// nulle : les vagues sinusoïdales, au micron.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub distortion: Option<Distortion>,
}

impl Default for Waves {
    fn default() -> Self {
        Self {
            spacing: 1.0,
            amplitude: 0.5,
            wavelength: 8.0,
            phase: 0.0,
            angle: 0.0,
            distortion: None,
        }
    }
}

/// Distorsion des vagues (R-050) : chaque ligne est déplacée
/// perpendiculairement à sa direction de I·g / √(1 + g²), g = 0,75 · le
/// bruit fractal du moteur (R-015) au point nominal de la ligne divisé par
/// l'échelle : toujours moins que I. Deux lignes
/// voisines ne se croisent jamais : là où le bruit les rapprocherait sous
/// l'épaisseur d'outil, elles sont écartées (ADR-0026).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Distortion {
    /// Intensité I : déplacement maximal (mm, ≥ 0 ; 0 : aucune distorsion).
    pub intensity: f64,
    /// Échelle : taille des ondulations du bruit (mm, > 0).
    pub scale: f64,
    /// Détails : octaves du bruit (1 à 4).
    pub octaves: u32,
    pub seed: u64,
}

impl Default for Distortion {
    fn default() -> Self {
        Self {
            intensity: 4.0,
            scale: 40.0,
            octaves: 2,
            seed: 1,
        }
    }
}

impl Distortion {
    /// Octaves au plus des détails.
    pub const MAX_OCTAVES: u32 = 4;
}

/// Rosette : cercle k de rayon R₀ + k·d (k ≥ 0), ondulé de n lobes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rosette {
    /// Nombre de lobes n par tour (≥ 1).
    pub lobes: u32,
    /// Rayon R₀ du premier cercle (mm, ≥ 0 ; un cercle de rayon nul est
    /// omis).
    pub radius: f64,
    /// Écart d entre deux cercles (mm).
    pub spacing: f64,
    /// Amplitude A (mm).
    pub amplitude: f64,
    /// Déphasage α ajouté d'un cercle au suivant (degrés).
    pub phase: f64,
    /// Amortissement vers le centre (0 à 1) : l'amplitude du cercle de
    /// rayon R vaut A·(1 − a + a·min(1, R / R_ext)), R_ext étant le rayon
    /// extérieur du masque vu du centre.
    pub damping: f64,
    /// Amplitude A₂ de la seconde harmonique (mm).
    pub harmonic: f64,
    /// Rang m de la seconde harmonique (≥ 1) : A₂·sin(m(nθ + k·α)).
    pub rank: u32,
}

impl Default for Rosette {
    fn default() -> Self {
        Self {
            lobes: 12,
            radius: 1.0,
            spacing: 0.5,
            amplitude: 0.3,
            phase: 0.0,
            damping: 0.0,
            harmonic: 0.0,
            rank: 3,
        }
    }
}

/// Grain d'orge : pour chaque k, deux ondes opposées de rayon R₀ + k·d.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Barleycorn {
    pub lobes: u32,
    pub radius: f64,
    pub spacing: f64,
    pub amplitude: f64,
    pub phase: f64,
}

impl Default for Barleycorn {
    fn default() -> Self {
        Self {
            lobes: 24,
            radius: 1.0,
            spacing: 0.6,
            amplitude: 0.3,
            phase: 0.0,
        }
    }
}

/// Moiré : famille 1, r = R₀ + k·d + A·sin(nθ + k·α) ; famille 2, même
/// rayon et n + s lobes. Leur battement dessine s pétales par tour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moire {
    pub lobes: u32,
    /// Symétrie s (1 à 4) : écart de fréquence entre les deux familles.
    pub symmetry: u32,
    /// Rayon R₀ du centre dégagé (mm) : aucun trait en deçà.
    pub radius: f64,
    pub spacing: f64,
    pub amplitude: f64,
    pub phase: f64,
}

impl Default for Moire {
    fn default() -> Self {
        Self {
            lobes: 24,
            symmetry: 3,
            radius: 2.0,
            spacing: 0.6,
            amplitude: 0.4,
            phase: 0.0,
        }
    }
}

/// Rose des vents : r = R₀ + k·d + A·|cos(n(θ − rotation))|^p (2n pointes).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compass {
    /// Rang n (≥ 1) : 2n pointes par tour.
    pub lobes: u32,
    pub radius: f64,
    pub spacing: f64,
    pub amplitude: f64,
    /// Exposant p (> 0) : grand, des pointes fines ; petit, des lobes
    /// larges.
    pub sharpness: f64,
    /// Rotation de la rose (degrés).
    pub rotation: f64,
}

impl Default for Compass {
    fn default() -> Self {
        Self {
            lobes: 8,
            radius: 1.0,
            spacing: 0.6,
            amplitude: 1.5,
            sharpness: 4.0,
            rotation: 0.0,
        }
    }
}

/// Soleil : rayon i d'angle rotation + 360·i / N, du rayon R₀ au bord du
/// masque ; torsion τ (l'angle croît de τ·r / R_ext) et ondulation
/// latérale A·sin(360·r / λ).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sunburst {
    /// Nombre de rayons N (≥ 1).
    pub rays: u32,
    /// Rayon R₀ où les rayons commencent (mm, ≥ 0).
    pub radius: f64,
    /// Torsion τ : rotation des rayons au bord du masque (degrés).
    pub twist: f64,
    /// Amplitude A de l'ondulation (mm).
    pub amplitude: f64,
    /// Longueur d'onde λ de l'ondulation (mm).
    pub wavelength: f64,
    pub rotation: f64,
}

impl Default for Sunburst {
    fn default() -> Self {
        Self {
            rays: 120,
            radius: 2.0,
            twist: 0.0,
            amplitude: 0.0,
            wavelength: 4.0,
            rotation: 0.0,
        }
    }
}

/// Spirales : N bras décalés de 360 / N, modulés de A·sin(m·θ), et en
/// option autant de bras en sens contraire.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spirals {
    /// Archimède (r = R₀ + pas·θ / 360) ou logarithmique (r = R₀·g^(θ / 360)).
    pub kind: SpiralKind,
    /// Nombre de bras N (≥ 1).
    pub arms: u32,
    /// Rayon de départ R₀ (mm ; > 0 pour une spirale logarithmique).
    pub radius: f64,
    /// Archimède : pas (mm gagnés par tour d'un bras).
    pub pitch: f64,
    /// Logarithmique : rapport g des rayons d'un tour au suivant (> 1).
    pub growth: f64,
    /// Logarithmique : nombre d'or, le rayon multiplié par φ à chaque quart
    /// de tour (g = φ⁴, `growth` ignoré).
    #[serde(skip_serializing_if = "is_false")]
    pub golden: bool,
    /// Amplitude A de la modulation (mm).
    pub amplitude: f64,
    /// Ondulations m de la modulation par tour.
    pub lobes: u32,
    /// Ajoute N bras tournant en sens contraire.
    #[serde(skip_serializing_if = "is_false")]
    pub counter: bool,
    pub rotation: f64,
}

impl Default for Spirals {
    fn default() -> Self {
        Self {
            kind: SpiralKind::Archimedean,
            arms: 6,
            radius: 1.0,
            pitch: 6.0,
            growth: 2.0,
            golden: false,
            amplitude: 0.0,
            lobes: 12,
            counter: false,
            rotation: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trochoid {
    /// Roue dans l'anneau (hypotrochoïde).
    #[default]
    Hypo,
    /// Roue autour de l'anneau (épitrochoïde).
    Epi,
}

/// Spirographe : anneau de rayon R, roue de rayon r = R·Q / P, stylo à
/// h·r du centre de la roue ; courbe fermée après Q / pgcd(P, Q) tours,
/// mise à l'échelle pour que son rayon extérieur vaille `radius`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spirograph {
    pub kind: Trochoid,
    /// Dents de l'anneau P (≥ 1).
    pub p: u32,
    /// Dents de la roue Q (≥ 1 ; < P pour une hypotrochoïde).
    pub q: u32,
    /// Position du stylo h : distance au centre de la roue / rayon de la
    /// roue (≥ 0).
    pub pen: f64,
    /// Rayon extérieur de la figure (mm).
    pub radius: f64,
    /// Nombre de copies (≥ 1).
    pub copies: u32,
    /// Réduction du rayon d'une copie à la suivante (mm).
    pub shrink: f64,
    /// Rotation d'une copie à la suivante (degrés).
    pub turn: f64,
    pub rotation: f64,
}

impl Default for Spirograph {
    fn default() -> Self {
        Self {
            kind: Trochoid::Hypo,
            p: 10,
            q: 3,
            pen: 0.8,
            radius: 15.0,
            copies: 1,
            shrink: 0.0,
            turn: 0.0,
            rotation: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HobnailCell {
    /// Familles perpendiculaires.
    #[default]
    Square,
    /// Familles à l'angle `angle`.
    Diamond,
}

/// Clous de Paris : deux familles de droites d'écart d, l'une à
/// `rotation`, l'autre à `rotation` + 90° (carrés) ou + `angle` (losanges).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Hobnail {
    pub cell: HobnailCell,
    /// Écart d entre deux droites parallèles (mm).
    pub spacing: f64,
    /// Angle des losanges (degrés, strictement entre 0 et 180).
    pub angle: f64,
    pub rotation: f64,
}

impl Default for Hobnail {
    fn default() -> Self {
        Self {
            cell: HobnailCell::Square,
            spacing: 1.0,
            angle: 60.0,
            rotation: 45.0,
        }
    }
}

/// Symétrie du tirage des orientations d'un Truchet gravé.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TruchetSymmetry {
    #[default]
    None,
    /// Miroir autour de l'axe horizontal du réseau (haut ↔ bas).
    Horizontal,
    /// Miroir autour de l'axe vertical du réseau (gauche ↔ droite).
    Vertical,
    /// Les deux miroirs.
    Both,
}

impl TruchetSymmetry {
    /// Miroirs (autour de l'axe vertical, autour de l'axe horizontal).
    pub fn mirrors(self) -> (bool, bool) {
        match self {
            TruchetSymmetry::None => (false, false),
            TruchetSymmetry::Horizontal => (false, true),
            TruchetSymmetry::Vertical => (true, false),
            TruchetSymmetry::Both => (true, true),
        }
    }
}

/// Truchet gravé (R-051, ADR-0027) : réseau de tuiles carrées de côté s,
/// la tuile (i, j) couvrant [i·s, (i + 1)·s] × [j·s, (j + 1)·s] dans le
/// repère tourné de l'angle, d'origine le centre du générateur plus le
/// décalage. Chaque tuile porte deux quarts de cercle de rayon s / 2
/// centrés sur deux coins opposés (orientation A : bas gauche et haut
/// droit ; B : la tuile tournée d'un quart de tour), ou une diagonale
/// (A : de haut gauche à bas droit). Les arcs qui se raccordent d'une
/// tuile à l'autre forment un seul trait (boucles et méandres).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EngraveTruchet {
    pub tile: TruchetTile,
    /// Côté d'une tuile (mm, > 0).
    pub side: f64,
    /// Rotation du réseau (degrés).
    pub angle: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    /// Part des tuiles dans l'orientation B (0 à 1), tirées selon la graine
    /// (0 ou 1 : motif régulier) ; sans effet là où le canal Forme agit.
    pub proportion: f64,
    pub seed: u64,
    /// Symétrie du tirage : les axes passent par l'origine du réseau.
    #[serde(skip_serializing_if = "is_default")]
    pub symmetry: TruchetSymmetry,
    /// Bord fermé (R-052, ADR-0028) : seules les tuiles entières qui
    /// tiennent dans le masque avec une réserve d'une demi-tuile sont
    /// gardées, et les extrémités du bord sont refermées deux par deux :
    /// toutes les courbes à arcs sont des boucles fermées. Absent : réseau
    /// coupé par le masque (R-051).
    #[serde(skip_serializing_if = "is_false")]
    pub closed_edge: bool,
    /// Ajuster au masque (R-052) : réseau centré sur la boîte du masque
    /// (dans son repère tourné), côté adapté pour un nombre entier de
    /// tuiles ; le décalage est alors sans effet. Côté réel :
    /// `engrave::truchet_fit`.
    #[serde(skip_serializing_if = "is_false")]
    pub fit_mask: bool,
}

impl Default for EngraveTruchet {
    fn default() -> Self {
        Self {
            tile: TruchetTile::Arcs,
            side: 6.0,
            angle: 0.0,
            offset_x: 0.0,
            offset_y: 0.0,
            proportion: 0.5,
            seed: 1,
            symmetry: TruchetSymmetry::None,
            closed_edge: false,
            fit_mask: false,
        }
    }
}

/// Masque d'un calque : là où ses traits sont gravés (toujours dans la
/// plaque réduite de la marge).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EngraveMask {
    /// Zone utile : plaque réduite de la marge, et zone perforée.
    #[default]
    Zone,
    /// Cadran : disque de rayon `outer`, ou anneau si `inner` > 0.
    Dial {
        center: Vec2,
        outer: f64,
        #[serde(default)]
        inner: f64,
    },
    /// Tracé fermé dessiné sur le canevas.
    Curve(Curve),
}

// ---------------------------------------------------------------------------
// Contrôleurs

/// Un contrôleur : une géométrie posée sur la plaque et, pour chaque canal
/// où il agit, une influence. Un même contrôleur peut agir sur plusieurs
/// canaux (« synchronisation »), avec une portée et une cible propres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Controller {
    pub id: u32,
    /// Nom donné par l'utilisateur (« Centre ») ; absent : « Point 1 »…
    /// Sans effet sur la géométrie (R-048).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub geometry: Geometry,
    /// Ligne ou courbe ouverte : n'agir que d'un côté.
    #[serde(default, skip_serializing_if = "is_default")]
    pub side: Side,
    /// Ligne ou courbe ouverte : prolonger les extrémités à l'infini.
    #[serde(default, skip_serializing_if = "is_false")]
    pub extend: bool,
    /// Tracé fermé : valeur cible pleine dans tout l'intérieur.
    #[serde(default, skip_serializing_if = "is_false")]
    pub fill: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<Influence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<Influence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<Influence>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph: Option<Influence>,
}

impl Controller {
    /// Contrôleur sans influence (à compléter canal par canal).
    pub fn new(id: u32, geometry: Geometry) -> Self {
        Self {
            id,
            name: None,
            geometry,
            side: Side::Both,
            extend: false,
            fill: false,
            size: None,
            morph: None,
            spacing: None,
            angle: None,
        }
    }

    pub fn influence(&self, ch: Channel) -> Option<&Influence> {
        match ch {
            Channel::Size => self.size.as_ref(),
            Channel::Spacing => self.spacing.as_ref(),
            Channel::Angle => self.angle.as_ref(),
            Channel::Morph => self.morph.as_ref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Geometry {
    Point {
        at: Vec2,
    },
    Line {
        a: Vec2,
        b: Vec2,
    },
    Curve(Curve),
    Circle {
        center: Vec2,
        radius: f64,
    },
    /// Ellipse de demi-axes `rx`, `ry`, tournée de `angle` degrés.
    Ellipse {
        center: Vec2,
        rx: f64,
        ry: f64,
        angle: f64,
    },
    /// Polygone régulier inscrit dans le cercle de rayon `radius`, premier
    /// sommet à `angle` degrés.
    Polygon {
        center: Vec2,
        radius: f64,
        sides: u32,
        angle: f64,
    },
    /// Image en niveaux de gris posée sur la plaque (coin bas gauche `at`) :
    /// sa luminance pilote le canal (sombre = valeur cible).
    Image {
        at: Vec2,
        width: f64,
        height: f64,
        raster: Raster,
    },
    /// Bruit lissé sur toute la plaque (sans portée) : ses maxima atteignent
    /// la valeur cible (voir `noise`).
    Noise {
        /// Taille des motifs du bruit (mm).
        scale: f64,
        /// Nombre d'octaves (1 à 6) : détails de plus en plus fins.
        #[serde(default = "one_u32")]
        octaves: u32,
        #[serde(default)]
        seed: u64,
        /// Décalage du bruit (mm) : le fait glisser sans en changer l'aspect.
        #[serde(default, skip_serializing_if = "is_default")]
        offset: Vec2,
    },
}

impl Geometry {
    /// Tracé fermé (remplissable).
    pub fn is_closed(&self) -> bool {
        match self {
            Geometry::Curve(c) => c.closed,
            Geometry::Circle { .. } | Geometry::Ellipse { .. } | Geometry::Polygon { .. } => true,
            _ => false,
        }
    }

    /// Contrôleur sans portée, qui couvre une surface (image, bruit).
    pub fn is_field(&self) -> bool {
        matches!(self, Geometry::Image { .. } | Geometry::Noise { .. })
    }

    /// Ligne ou courbe ouverte (côté unique, extension).
    pub fn is_open_path(&self) -> bool {
        matches!(self, Geometry::Line { .. }) || matches!(self, Geometry::Curve(c) if !c.closed)
    }
}

/// Image en niveaux de gris : `luma` contient `width × height` octets
/// (ligne du haut d'abord), encodés en base64.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub luma: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Both,
    /// À gauche dans le sens du tracé.
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Influence {
    /// Distance (mm) à laquelle l'influence s'annule (sans objet pour une
    /// image ou un bruit).
    pub reach: f64,
    /// Valeur atteinte sur le contrôleur (mm pour la taille et l'espacement,
    /// degrés pour l'angle).
    pub target: f64,
    /// Seuil franc : valeur cible pleine dans la portée, aucune au-delà.
    #[serde(default)]
    pub hard_edge: bool,
    /// Image : les zones claires (au lieu des sombres) atteignent la cible ;
    /// bruit : ses minima (au lieu de ses maxima).
    #[serde(default, skip_serializing_if = "is_false")]
    pub invert: bool,
    /// Image, bruit : contraste (1 = valeur telle quelle).
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub contrast: f64,
    /// Angle : rotation inversée de l'autre côté du contrôleur.
    #[serde(default, skip_serializing_if = "is_false")]
    pub symmetric: bool,
    /// Angle : rotation arrondie à ce pas (degrés), 0 = continu.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub step: f64,
    /// Taille : disparition aléatoire de perforations dans la portée.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cull: Option<Cull>,
    /// Répétition : dégradé rendu périodique (bandes, ondes). Sans objet
    /// pour une image ou un bruit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    /// Image : niveau de noir de référence (0 à 255) ; les pixels plus
    /// sombres deviennent noirs, la plage noir → blanc est étalée.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub black: f64,
    /// Image : niveau de blanc de référence (0 à 255, plus grand que le noir).
    #[serde(default = "two_fifty_five", skip_serializing_if = "is_two_fifty_five")]
    pub white: f64,
    /// Image : gamma (> 0, 1 = luminance telle quelle) ; la luminance
    /// devient `l^(1/gamma)` : plus grand éclaircit les tons moyens.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub gamma: f64,
    /// Image : seuil (0 à 255, 0 = désactivé) ; la luminance (ou la force
    /// des contours) ne prend plus que deux valeurs, de part et d'autre.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub threshold: f64,
    /// Image : mode Contours ; le poids vient de la force des contours de
    /// l'image et non de sa luminance (voir `raster::Luma::edges`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edges: Option<Edges>,
}

/// Mode Contours d'une image : force des contours (gradient de Sobel après
/// un léger flou), étendue de part et d'autre du contour.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edges {
    /// Épaisseur de la bande d'influence d'un contour franc (mm, ≥ 0) :
    /// le poids décroît jusqu'à 0 à `width / 2` de part et d'autre.
    pub width: f64,
}

impl Influence {
    /// Réglages de l'image (niveaux, gamma, seuil, contours) à leur valeur
    /// neutre : la luminance telle quelle.
    pub fn image_is_neutral(&self) -> bool {
        self.black == 0.0
            && self.white == 255.0
            && self.gamma == 1.0
            && self.threshold == 0.0
            && self.edges.is_none()
    }
}

/// Répétition d'une influence : le poids devient
/// `onde(distance / période + phase / 360°) × atténuation`. La portée reste
/// l'enveloppe (les ondes s'effacent à la portée), sauf `everywhere`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Repeat {
    /// Distance entre deux crêtes (mm), > 0.
    pub period: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub wave: Wave,
    /// Décalage de l'onde (degrés ; 360 = une période, 180 échange crêtes et creux).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub phase: f64,
    /// Partout : sans atténuation, la portée est ignorée.
    #[serde(default, skip_serializing_if = "is_false")]
    pub everywhere: bool,
}

/// Forme d'onde de la répétition, de 1 (crête, cible) à 0 (creux, base).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Wave {
    #[default]
    Sine,
    Triangle,
    /// Créneau à 50 % : la cible sur la demi-période centrée sur la crête.
    Square,
    /// Dent de scie : la cible sur la crête, décroissance linéaire jusqu'à
    /// la crête suivante.
    Saw,
}

impl Influence {
    pub fn new(reach: f64, target: f64) -> Self {
        Self {
            reach,
            target,
            hard_edge: false,
            invert: false,
            contrast: 1.0,
            symmetric: false,
            step: 0.0,
            cull: None,
            repeat: None,
            black: 0.0,
            white: 255.0,
            gamma: 1.0,
            threshold: 0.0,
            edges: None,
        }
    }
}

/// Disparition aléatoire : probabilité `amount` (0 à 1), répartie selon `mode`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cull {
    pub amount: f64,
    #[serde(default)]
    pub mode: CullMode,
    #[serde(default)]
    pub seed: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CullMode {
    /// Plus probable près du contrôleur.
    #[default]
    Center,
    /// Plus probable vers la limite de la portée.
    Edge,
    /// Même probabilité dans toute la portée.
    Uniform,
}

/// Canaux pilotés par les contrôleurs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Size,
    Spacing,
    Angle,
    /// Morphing vers la forme cible (0 à 1).
    Morph,
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_one(v: &f64) -> bool {
    *v == 1.0
}

fn one() -> f64 {
    1.0
}

fn two_fifty_five() -> f64 {
    255.0
}

fn is_two_fifty_five(v: &f64) -> bool {
    *v == 255.0
}

fn ninety() -> f64 {
    90.0
}

fn two() -> f64 {
    2.0
}

fn forty() -> f64 {
    40.0
}

fn thirty() -> f64 {
    30.0
}

fn one_u64() -> u64 {
    1
}

fn six() -> u32 {
    6
}

fn yes() -> bool {
    true
}

fn is_true(b: &bool) -> bool {
    *b
}

fn is_half(v: &f64) -> bool {
    *v == 0.5
}

fn one_u32() -> u32 {
    1
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_json() {
        let p = Project::example();
        let back = Project::from_json(&p.to_json()).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn missing_fields_take_defaults() {
        let p = Project::from_json(
            r#"{"format":"fabvents.project","version":1,"plate":{"width":120}}"#,
        )
        .unwrap();
        assert_eq!(p.plate.width, 120.0);
        assert_eq!(p.plate.height, Plate::default().height);
        assert_eq!(p.layout, Layout::default());
    }

    #[test]
    fn rejects_foreign_or_newer_files() {
        assert_eq!(
            Project::from_json(r#"{"a":1}"#),
            Err(ProjectError::NotAProject)
        );
        assert_eq!(
            Project::from_json(r#"{"format":"fabvents.project","version":99}"#),
            Err(ProjectError::TooNew(99))
        );
        assert!(matches!(
            Project::from_json("{"),
            Err(ProjectError::Syntax(_))
        ));
    }

    #[test]
    fn version_1_files_are_read() {
        let v1 = r#"{"format":"fabvents.project","version":1,"name":"","plate":{"outline":"rectangle","width":200.0,"height":150.0,"corner_radius":6.0,"thickness":3.0,"margin":6.0},"layout":{"mode":"grid","pattern":"hexagonal","pitch_x":8.0,"pitch_y":8.0,"angle":0.0,"offset_x":0.0,"offset_y":0.0,"row_twist":0.0,"col_twist":0.0},"shape":{"kind":{"type":"circle"},"size":5.0,"rotation":0.0},"edge":"whole","fabrication":{"min_size":0.5,"min_bridge":1.0},"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":100.0,"y":75.0}},"size":{"reach":70.0,"target":7.0,"hard_edge":false}}]}"#;
        let p = Project::from_json(v1).unwrap();
        assert_eq!(p, Project::example());
        assert_eq!(p.version, VERSION);
    }

    #[test]
    fn version_5_files_are_read_unchanged() {
        // Projet écrit par FabVents 1.0 (format 5) : ni bruit ni dispersion.
        let v5 = r#"{"format":"fabvents.project","version":5,"name":"","plate":{"outline":"rectangle","width":200.0,"height":150.0,"corner_radius":6.0,"thickness":3.0,"margin":6.0},"layout":{"mode":"grid","pattern":"hexagonal","pitch_x":8.0,"pitch_y":8.0,"angle":0.0,"offset_x":0.0,"offset_y":0.0,"row_twist":0.0,"col_twist":0.0},"shape":{"kind":{"type":"circle"},"size":5.0,"rotation":0.0},"edge":"whole","fabrication":{"min_size":0.5,"min_bridge":1.0},"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":100.0,"y":75.0}},"size":{"reach":70.0,"target":7.0,"hard_edge":false}}]}"#;
        let p = Project::from_json(v5).unwrap();
        assert_eq!(p, Project::example());
        assert_eq!(p.shape.scatter, Scatter::default());
        assert_eq!(p.version, VERSION);
        // Réécrit sans champ nouveau : le fichier reste lisible par la 1.0, à la version près.
        let json = p.to_json();
        assert!(!json.contains("scatter") && !json.contains("noise"));
        assert!(!json.contains("repeat") && !json.contains("alternate"));
        assert_eq!(json.replace(r#""version":6"#, r#""version":5"#), v5);
    }

    #[test]
    fn controller_name_is_optional_and_kept() {
        // Sans nom (v5 et projets v6 existants) : rien d'écrit, fichier identique.
        let p = Project::example();
        assert!(p.controllers[0].name.is_none());
        assert!(p.to_json().contains(r#""controllers":[{"id":1,"geometry""#));
        // Nommé (R-048) : relu tel quel après enregistrement.
        let json = r#"{"format":"fabvents.project","version":6,"controllers":[{"id":3,"name":"Centre","geometry":{"type":"point","at":{"x":10,"y":20}},"size":{"reach":30,"target":6,"hard_edge":false}}]}"#;
        let p = Project::from_json(json).unwrap();
        assert_eq!(p.controllers[0].name.as_deref(), Some("Centre"));
        let back = Project::from_json(&p.to_json()).unwrap();
        assert_eq!(back, p);
        assert!(p.to_json().contains(r#""id":3,"name":"Centre","geometry""#));
    }

    #[test]
    fn flow_and_voronoi_v1_3_fields_roundtrip() {
        // Projet v5 : ni semis complet, ni turbulence, ni étirement.
        let v5 = r#"{"format":"fabvents.project","version":5,"layout":{"mode":"flow","spacing":6.0,"angle":10.0,"width":2.0,"ends":"flat"}}"#;
        let p = Project::from_json(v5).unwrap();
        let Layout::Flow(f) = &p.layout else {
            panic!("{:?}", p.layout)
        };
        assert!(f.legacy() && !f.fill);
        let json = p.to_json();
        assert!(!json.contains("\"fill\"") && !json.contains("turbulence"));
        let json = r#"{"format":"fabvents.project","version":6,"layout":{"mode":"flow","fill":true,"turbulence":{"amplitude":20},"wave":{"wavelength":25},"swirl":{"center":{"x":40,"y":30},"inward":15}}}"#;
        let p = Project::from_json(json).unwrap();
        let Layout::Flow(f) = &p.layout else {
            panic!("{:?}", p.layout)
        };
        assert!(f.fill && !f.legacy());
        let t = f.turbulence.as_ref().unwrap();
        assert_eq!((t.amplitude, t.scale, t.seed), (20.0, 40.0, 1));
        let w = f.wave.as_ref().unwrap();
        assert_eq!((w.amplitude, w.wavelength), (30.0, 25.0));
        assert_eq!(f.swirl.as_ref().unwrap().inward, 15.0);
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);

        let v5 = r#"{"format":"fabvents.project","version":5,"layout":{"mode":"voronoi","spacing":7.0}}"#;
        let p = Project::from_json(v5).unwrap();
        let Layout::Voronoi(v) = &p.layout else {
            panic!("{:?}", p.layout)
        };
        assert_eq!((v.stretch, v.stretch_angle), (1.0, 0.0));
        assert!(!p.to_json().contains("stretch"));
        let json = r#"{"format":"fabvents.project","version":6,"layout":{"mode":"voronoi","stretch":3.0,"stretch_angle":75.0}}"#;
        let p = Project::from_json(json).unwrap();
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn turing_layout_roundtrips_with_defaults() {
        let json = r#"{"format":"fabvents.project","version":6,"layout":{"mode":"turing","preset":"fingerprint","scale":3.5}}"#;
        let p = Project::from_json(json).unwrap();
        let Layout::Turing(t) = &p.layout else {
            panic!("{:?}", p.layout)
        };
        assert_eq!(t.preset, TuringPreset::Fingerprint);
        assert_eq!(t.scale, 3.5);
        assert_eq!(t.open, Turing::default().open);
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
        for (preset, name) in [
            (TuringPreset::Labyrinth, "labyrinth"),
            (TuringPreset::Spots, "spots"),
            (TuringPreset::Stripes, "stripes"),
        ] {
            let s = serde_json::to_string(&preset).unwrap();
            assert_eq!(s, format!("\"{name}\""));
        }
    }

    #[test]
    fn contour_layout_roundtrips_with_defaults() {
        let json =
            r#"{"format":"fabvents.project","version":6,"layout":{"mode":"contour","pitch":6}}"#;
        let p = Project::from_json(json).unwrap();
        let Layout::Contour(c) = &p.layout else {
            panic!("{:?}", p.layout)
        };
        assert_eq!(c.pitch, 6.0);
        assert_eq!(c.spacing, ContourLayout::default().spacing);
        assert_eq!((c.start, c.first()), (None, 3.0));
        assert!(c.orient && !c.stagger && !c.around_features && c.rows == 0);
        assert_eq!(p.layout.base_spacing(), Some(8.0));
        assert_eq!(p.layout.pitch_link(), Some(&PitchLink::default()));
        let out = p.to_json();
        assert!(
            !out.contains("start") && !out.contains("pitch_link"),
            "{out}"
        );
        assert_eq!(Project::from_json(&out).unwrap(), p);
        let json = r#"{"format":"fabvents.project","version":6,"layout":{"mode":"contour","start":0,"stagger":true,"around_features":true}}"#;
        let p = Project::from_json(json).unwrap();
        let Layout::Contour(c) = &p.layout else {
            unreachable!()
        };
        assert_eq!(c.first(), 0.0);
        assert!(c.stagger && c.around_features);
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn veins_layout_roundtrips_with_defaults() {
        let json = r#"{"format":"fabvents.project","version":6,"layout":{"mode":"veins","roots":"bottom","trunk":4}}"#;
        let p = Project::from_json(json).unwrap();
        let Layout::Veins(v) = &p.layout else {
            panic!("{:?}", p.layout)
        };
        assert_eq!(v.roots, VeinRoots::Bottom);
        assert_eq!(v.trunk, 4.0);
        assert_eq!(v.tip, Veins::default().tip);
        assert!(v.points.is_empty());
        let out = p.to_json();
        assert!(!out.contains("points"), "{out}");
        assert_eq!(Project::from_json(&out).unwrap(), p);
        let json = r#"{"format":"fabvents.project","version":6,"layout":{"mode":"veins","points":[{"x":10,"y":5}]}}"#;
        let p = Project::from_json(json).unwrap();
        let Layout::Veins(v) = &p.layout else {
            unreachable!()
        };
        assert_eq!(v.roots, VeinRoots::Points);
        assert_eq!(v.points, vec![Vec2::new(10.0, 5.0)]);
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn v5_spiral_and_rings_are_read_unchanged() {
        // Spirale et anneaux écrits par FabVents 1.0 (format 5).
        let spiral = r#"{"mode":"spiral","pitch":6.0,"spacing":5.0,"start":2.0,"clockwise":true,"offset_x":0.0,"offset_y":0.0,"orient":true}"#;
        let rings = r#"{"mode":"concentric","pitch":6.0,"spacing":5.0,"start":0.0,"phase":3.0,"offset_x":0.0,"offset_y":0.0,"orient":false}"#;
        for json in [spiral, rings] {
            let l: Layout = serde_json::from_str(json).unwrap();
            match &l {
                Layout::Spiral(s) => {
                    assert_eq!(s.kind, SpiralKind::Archimedean);
                    assert_eq!(s.spacing_mode, SpiralSpacing::Constant);
                }
                Layout::Concentric(c) => assert_eq!(c.polygon, None),
                _ => unreachable!(),
            }
            // Réécrits sans champ nouveau.
            assert_eq!(serde_json::to_string(&l).unwrap(), json);
        }
        let g = Layout::Grid(Grid::default());
        assert!(!serde_json::to_string(&g).unwrap().contains("wave"));
    }

    #[test]
    fn v5_layouts_read_with_a_free_pitch_and_linked_pitch_roundtrips() {
        // Dispositions écrites par FabVents 1.0 (format 5) : pas libre.
        for json in [
            r#"{"mode":"grid","pattern":"square","pitch_x":7.0,"pitch_y":9.0,"angle":0.0,"offset_x":0.0,"offset_y":0.0,"row_twist":0.0,"col_twist":0.0}"#,
            r#"{"mode":"random","spacing":6.0,"seed":3}"#,
            r#"{"mode":"fibonacci","spacing":6.0,"divergence":137.0,"offset_x":0.0,"offset_y":0.0,"orient":false}"#,
            r#"{"mode":"cross_hatch","line_spacing":10.0,"step":8.0,"angle":45.0,"cross":90.0,"offset_x":0.0,"offset_y":0.0}"#,
            r#"{"mode":"path","paths":[],"spacing":8.0,"rows":2,"row_gap":5.0,"orient":true}"#,
        ] {
            let l: Layout = serde_json::from_str(json).unwrap();
            assert_eq!(l.pitch_link(), Some(&PitchLink::default()));
            assert_eq!(l.linked_pitch(), None);
            assert_eq!(serde_json::to_string(&l).unwrap(), json);
        }
        let linked = Layout::Polar(Polar {
            pitch_link: PitchLink {
                mode: PitchMode::Gap,
                gap: 2.0,
                ..PitchLink::default()
            },
            ..Polar::default()
        });
        let json = serde_json::to_string(&linked).unwrap();
        assert!(json.contains(r#""pitch_link":{"mode":"gap""#), "{json}");
        let back: Layout = serde_json::from_str(&json).unwrap();
        assert_eq!(back, linked);
        assert_eq!(back.linked_pitch().unwrap().along(5.0), 7.0);
        // Valeurs partielles : les autres prennent leur défaut.
        let l: Layout = serde_json::from_str(
            r#"{"mode":"random","spacing":6.0,"seed":3,"pitch_link":{"mode":"proportional","factor":2}}"#,
        )
        .unwrap();
        let link = l.linked_pitch().unwrap();
        assert_eq!((link.along(4.0), link.across(4.0)), (8.0, 6.0));
        // Les dispositions qui règlent leur nervure n'ont pas de mode de pas.
        assert_eq!(Layout::Mesh(Mesh::default()).pitch_link(), None);
        assert_eq!(Layout::Voronoi(Voronoi::default()).pitch_link(), None);
    }

    #[test]
    fn log_spiral_polygon_rings_and_wave_roundtrip() {
        let layouts = [
            Layout::Spiral(Spiral {
                kind: SpiralKind::Logarithmic,
                growth: 0.25,
                spacing_mode: SpiralSpacing::Proportional,
                start: 6.0,
                ..Spiral::default()
            }),
            Layout::Concentric(Concentric {
                polygon: Some(RingPolygon {
                    sides: 4,
                    rotation: 15.0,
                    vertices: false,
                }),
                ..Concentric::default()
            }),
            Layout::Grid(Grid {
                wave: Some(GridWave {
                    axis: WaveAxis::Columns,
                    amplitude: 3.0,
                    wavelength: 30.0,
                    phase: 90.0,
                    along: false,
                    orient: false,
                }),
                ..Grid::default()
            }),
        ];
        for l in layouts {
            let json = serde_json::to_string(&l).unwrap();
            assert_eq!(serde_json::from_str::<Layout>(&json).unwrap(), l);
        }
        // Écrits à la main (agent, CLI) : réglages absents à leur valeur par défaut.
        let g: Grid = serde_json::from_str(r#"{"wave":{"amplitude":4}}"#).unwrap();
        assert_eq!(
            g.wave,
            Some(GridWave {
                amplitude: 4.0,
                ..GridWave::default()
            })
        );
        let c: Concentric = serde_json::from_str(r#"{"polygon":{}}"#).unwrap();
        assert_eq!(c.polygon, Some(RingPolygon::default()));
        let s: Spiral = serde_json::from_str(r#"{"kind":"logarithmic","start":5}"#).unwrap();
        assert_eq!(s.growth, 0.5);
    }

    #[test]
    fn noise_and_scatter_roundtrip() {
        let mut p = Project::example();
        p.controllers.push(Controller {
            angle: Some(Influence {
                symmetric: true,
                contrast: 1.5,
                ..Influence::new(0.0, 30.0)
            }),
            ..Controller::new(
                2,
                Geometry::Noise {
                    scale: 25.0,
                    octaves: 3,
                    seed: 9,
                    offset: Vec2::new(4.0, -2.0),
                },
            )
        });
        p.shape.scatter = Scatter {
            size: 0.2,
            angle: 10.0,
            position: 0.5,
            seed: 4,
        };
        let json = p.to_json();
        assert!(json.contains(r#""type":"noise""#));
        assert!(json.contains(r#""scatter":{"size":0.2"#));
        assert_eq!(Project::from_json(&json).unwrap(), p);
        // Bruit minimal écrit à la main (agent, CLI) : octaves 1, graine 0, sans décalage.
        let c: Controller = serde_json::from_str(
            r#"{"id":3,"geometry":{"type":"noise","scale":12},"size":{"reach":0,"target":4}}"#,
        )
        .unwrap();
        assert_eq!(
            c.geometry,
            Geometry::Noise {
                scale: 12.0,
                octaves: 1,
                seed: 0,
                offset: Vec2::ZERO
            }
        );
        assert!(c.geometry.is_field());
    }

    #[test]
    fn repeat_and_alternate_roundtrip() {
        let mut p = Project::example();
        p.controllers[0].size.as_mut().unwrap().repeat = Some(Repeat {
            period: 12.0,
            wave: Wave::Square,
            phase: 45.0,
            everywhere: true,
        });
        p.layout = Layout::Grid(Grid {
            alternate: Some(Alternate {
                mode: AlternateMode::Rows,
                rotation: 180.0,
                offset_x: 0.0,
                offset_y: 2.5,
            }),
            ..Grid::default()
        });
        let json = p.to_json();
        assert!(json.contains(
            r#""repeat":{"period":12.0,"wave":"square","phase":45.0,"everywhere":true}"#
        ));
        assert!(json.contains(
            r#""alternate":{"mode":"rows","rotation":180.0,"offset_x":0.0,"offset_y":2.5}"#
        ));
        assert_eq!(Project::from_json(&json).unwrap(), p);
        // Écrits à la main (agent, CLI) : sinus sans phase, limité à la portée ;
        // damier tourné de 90° sans décalage.
        let i: Influence =
            serde_json::from_str(r#"{"reach":30,"target":6,"repeat":{"period":10}}"#).unwrap();
        assert_eq!(
            i.repeat,
            Some(Repeat {
                period: 10.0,
                wave: Wave::Sine,
                phase: 0.0,
                everywhere: false
            })
        );
        let g: Grid = serde_json::from_str(r#"{"alternate":{"mode":"checker"}}"#).unwrap();
        assert_eq!(g.alternate, Some(Alternate::default()));
    }

    /// Réglages de l'image (R-027) : absents d'un projet v5, lus à leur
    /// valeur neutre, jamais écrits tant qu'ils y restent ; aller-retour.
    #[test]
    fn image_adjustments_default_and_roundtrip() {
        let v5 = r#"{"format":"fabvents.project","version":5,"name":"","plate":{"outline":"rectangle","width":100.0,"height":80.0,"corner_radius":0.0,"thickness":3.0,"margin":4.0},"layout":{"mode":"grid","pattern":"hexagonal","pitch_x":8.0,"pitch_y":8.0,"angle":0.0,"offset_x":0.0,"offset_y":0.0,"row_twist":0.0,"col_twist":0.0},"shape":{"kind":{"type":"circle"},"size":5.0,"rotation":0.0},"edge":"whole","fabrication":{"min_size":0.5,"min_bridge":1.0},"controllers":[{"id":1,"geometry":{"type":"image","at":{"x":0.0,"y":0.0},"width":100.0,"height":80.0,"raster":{"width":2,"height":1,"luma":"AP8="}},"size":{"reach":1.0,"target":7.0,"hard_edge":false,"contrast":1.5}}]}"#;
        let p = Project::from_json(v5).unwrap();
        let i = p.controllers[0].size.as_ref().unwrap();
        assert!(i.image_is_neutral());
        assert_eq!(
            (i.black, i.white, i.gamma, i.threshold),
            (0.0, 255.0, 1.0, 0.0)
        );
        let json = p.to_json();
        for k in ["black", "white", "gamma", "threshold", "edges"] {
            assert!(!json.contains(k), "{k}");
        }
        let mut q = p.clone();
        let i = q.controllers[0].size.as_mut().unwrap();
        i.black = 20.0;
        i.white = 230.0;
        i.gamma = 1.8;
        i.threshold = 128.0;
        i.edges = Some(Edges { width: 2.5 });
        let json = q.to_json();
        assert!(json.contains(r#""edges":{"width":2.5}"#), "{json}");
        assert_eq!(Project::from_json(&json).unwrap(), q);
    }

    #[test]
    fn plate_features_roundtrip() {
        let mut p = Project::example();
        p.plate.zone = Zone::Circle {
            center: Vec2::new(100.0, 75.0),
            diameter: 120.0,
        };
        p.features.push(Feature {
            id: 1,
            shape: FeatureShape::Circle {
                center: Vec2::new(10.0, 10.0),
                diameter: 4.3,
            },
            cut: true,
            clearance: 2.0,
        });
        p.edge = EdgeMode::Clip;
        let json = p.to_json();
        assert!(json.contains(r#""edge":"clip""#));
        assert_eq!(Project::from_json(&json).unwrap(), p);
        // Sans zone ni élément, rien n'est écrit.
        let plain = Project::example().to_json();
        assert!(!plain.contains("zone") && !plain.contains("features"));
    }

    #[test]
    fn new_geometries_roundtrip() {
        let mut p = Project::example();
        p.layout = Layout::Path(PathLayout {
            paths: vec![Curve {
                points: vec![Vec2::new(10.0, 10.0), Vec2::new(90.0, 40.0)],
                closed: false,
                fillets: vec![],
            }],
            ..PathLayout::default()
        });
        let mut c = Controller::new(
            2,
            Geometry::Curve(Curve {
                points: vec![Vec2::ZERO, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0)],
                closed: true,
                fillets: vec![0.0, 2.0, 0.0],
            }),
        );
        c.fill = true;
        c.angle = Some(Influence {
            symmetric: true,
            step: 15.0,
            ..Influence::new(20.0, 45.0)
        });
        p.controllers.push(c);
        let json = p.to_json();
        assert!(json.contains(r#""mode":"path""#));
        assert!(json.contains(r#""type":"curve""#));
        assert!(!json.contains("contrast"));
        assert_eq!(Project::from_json(&json).unwrap(), p);
    }

    #[test]
    fn tagged_enums_are_readable() {
        let json = Project::example().to_json();
        assert!(json.contains(r#""mode":"grid""#));
        assert!(json.contains(r#""type":"point""#));
        assert!(json.contains(r#""type":"circle""#));
    }

    #[test]
    fn new_shape_kinds_round_trip() {
        let kinds = [
            (
                ShapeKind::BridgedRing {
                    width: 0.2,
                    bridges: 4,
                    bridge: 1.5,
                },
                r#"{"type":"bridged_ring","width":0.2,"bridges":4,"bridge":1.5}"#,
            ),
            (
                ShapeKind::Diamond {
                    aspect: 2.0,
                    corner: 0.5,
                },
                r#"{"type":"diamond","aspect":2.0,"corner":0.5}"#,
            ),
            (
                ShapeKind::Cross {
                    arm: 0.3,
                    corner: 0.0,
                },
                r#"{"type":"cross","arm":0.3,"corner":0.0}"#,
            ),
            (
                ShapeKind::Chevron {
                    opening: 90.0,
                    thickness: 0.2,
                    corner: 0.0,
                },
                r#"{"type":"chevron","opening":90.0,"thickness":0.2,"corner":0.0}"#,
            ),
            (
                ShapeKind::Ellipse { aspect: 0.5 },
                r#"{"type":"ellipse","aspect":0.5}"#,
            ),
            (
                ShapeKind::Leaf {
                    aspect: 0.5,
                    tip: 0.4,
                },
                r#"{"type":"leaf","aspect":0.5,"tip":0.4}"#,
            ),
        ];
        for (k, json) in kinds {
            assert_eq!(serde_json::to_string(&k).unwrap(), json);
            let mut p = Project::example();
            p.shape.kind = k;
            assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
        }
        // Les projets existants ne changent pas : même format, même version.
        assert_eq!(VERSION, 6);
    }
}
