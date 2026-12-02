// Types du projet et du rapport, calqués sur `fabvents-core` (sérialisation
// serde). Millimètres et degrés ; repère de la plaque : origine en bas à
// gauche, Y vers le haut.

export type Vec2 = { x: number; y: number };

export type Outline = 'rectangle' | 'circle' | 'ellipse' | 'custom';

export interface Plate {
  outline: Outline;
  width: number;
  height: number;
  corner_radius: number;
  thickness: number;
  margin: number;
  /** Contour libre (`outline: 'custom'`), dans [0, width] × [0, height]. */
  custom?: Vec2[];
  /** Zone perforée (absente : toute la plaque). */
  zone?: Zone;
}

export type Zone =
  | { type: 'plate' }
  | { type: 'circle'; center: Vec2; diameter: number }
  | { type: 'rectangle'; center: Vec2; width: number; height: number; corner: number };

export type FeatureShape =
  | { type: 'circle'; center: Vec2; diameter: number }
  | { type: 'rectangle'; center: Vec2; width: number; height: number; corner: number }
  | ({ type: 'curve' } & Curve);

/** Trou de fixation (`cut`) ou zone réservée, et sa garde (mm). */
export interface Feature {
  id: number;
  shape: FeatureShape;
  cut: boolean;
  clearance: number;
}

export type GridPattern = 'square' | 'hexagonal' | 'staggered';

/** Mode de pas (R-031) : libre (mm), proportionnel (facteur × taille de
 *  référence), écart constant (taille de référence + écart). */
export type PitchMode = 'free' | 'proportional' | 'gap';

/** Pas lié à la taille des perforations. Taille de référence : diamètre du
 *  cercle circonscrit à la forme. Valeurs « le long » (`factor`, `gap`) et
 *  « entre les lignes » (`*_across`). */
export interface PitchLink {
  mode: PitchMode;
  factor: number;
  factor_across: number;
  /** mm */
  gap: number;
  /** mm */
  gap_across: number;
}

export const FREE_PITCH: PitchLink = { mode: 'free', factor: 1.5, factor_across: 1.5, gap: 1.5, gap_across: 1.5 };

export interface GridLayout {
  mode: 'grid';
  pattern: GridPattern;
  pitch_x: number;
  pitch_y: number;
  angle: number;
  offset_x: number;
  offset_y: number;
  row_twist: number;
  col_twist: number;
  /** Alternance une case sur deux (absente : aucune). */
  alternate?: Alternate;
  /** Ondulation des rangées ou des colonnes (absente : grille droite). */
  wave?: GridWave;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
}

export type WaveAxis = 'rows' | 'columns';

/** Ondulation de la grille, dans son repère : la ligne n suit
 *  amplitude · sin(2π·t / longueur d'onde + n · déphasage). */
export interface GridWave {
  axis: WaveAxis;
  /** Amplitude (mm, ≥ 0). */
  amplitude: number;
  /** Longueur d'onde (mm, > 0). */
  wavelength: number;
  /** Déphasage d'une ligne à la suivante (degrés). */
  phase: number;
  /** Pas mesuré le long de la vague (sinon projeté). */
  along: boolean;
  /** Formes orientées selon la tangente de la vague. */
  orient: boolean;
}

export type AlternateMode = 'checker' | 'rows' | 'columns';

/** Alternance de la grille : rotation (degrés) et décalage (mm, repère de la grille) des cases d'indice impair. */
export interface Alternate {
  mode: AlternateMode;
  rotation: number;
  offset_x: number;
  offset_y: number;
}

export interface Curve {
  points: Vec2[];
  closed: boolean;
  /** Rayon de congé par nœud (vide : aucun). */
  fillets?: number[];
}

export interface RandomLayout {
  mode: 'random';
  spacing: number;
  seed: number;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
}

export type SpiralKind = 'archimedean' | 'logarithmic';
export type SpiralSpacing = 'constant' | 'proportional';

export interface SpiralLayout {
  mode: 'spiral';
  /** Absent : Archimède. */
  kind?: SpiralKind;
  /** Écart entre spires (mm), Archimède. */
  pitch: number;
  /** Croissance du rayon par tour (0,5 = 50 %), logarithmique ; absente : 0,5. */
  growth?: number;
  spacing: number;
  /** Absent : constant ; proportionnel : espacement × rayon / départ. */
  spacing_mode?: SpiralSpacing;
  start: number;
  clockwise: boolean;
  offset_x: number;
  offset_y: number;
  orient: boolean;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
}

export interface ConcentricLayout {
  mode: 'concentric';
  pitch: number;
  spacing: number;
  start: number;
  phase: number;
  offset_x: number;
  offset_y: number;
  orient: boolean;
  /** Anneaux polygonaux (absents : cercles). */
  polygon?: RingPolygon;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
}

/** Le long du contour (R-024) : rangées parallèles au contour de la zone
 *  utile, de plus en plus petites vers l'intérieur. */
export interface ContourLayout {
  mode: 'contour';
  /** Pas entre deux rangées (mm). */
  pitch: number;
  /** Espacement le long d'une rangée (mm), base du canal Espacement. */
  spacing: number;
  /** Retrait de la première rangée depuis le contour (mm) ; absent : un demi-pas. */
  start?: number | null;
  /** Nombre maximal de rangées ; 0 : jusqu'au remplissage. */
  rows: number;
  /** Une rangée sur deux décalée d'un demi-espacement. */
  stagger: boolean;
  orient: boolean;
  /** Les rangées font aussi le tour des éléments de plaque (avec leur garde). */
  around_features: boolean;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
}

/** Anneau polygonal régulier : départ et pas mesurés entre côtés parallèles. */
export interface RingPolygon {
  /** 3 à 12. */
  sides: number;
  /** Degrés ; 0 : un côté à plat en bas. */
  rotation: number;
  /** Une perforation sur chaque sommet. */
  vertices: boolean;
}

export type MeshCell = 'hexagon' | 'square' | 'triangle' | 'rhombus';

/** Maillage : cellules d'un réseau régulier réduites de la demi-nervure,
 *  arrondies du congé. */
export interface MeshLayout {
  mode: 'mesh';
  cell: MeshCell;
  /** Diamètre du cercle inscrit dans la cellule, nervure comprise (mm). */
  pitch: number;
  /** Nervure (mm), base du canal Taille. */
  rib: number;
  /** Congé (mm) ; le canal Morphing le mène jusqu'au cercle inscrit. */
  fillet: number;
  angle: number;
  /** Angle aigu du losange (degrés, 30 à 90). */
  acute: number;
  offset_x: number;
  offset_y: number;
}

export type PolarCount = 'fixed' | 'doubling';
export type PolarOrient = 'none' | 'radial' | 'tangential';

/** Rayons : anneaux dont les perforations tombent sur des rayons communs. */
export interface PolarLayout {
  mode: 'polar';
  spokes: number;
  count: PolarCount;
  /** Écart entre anneaux (mm), base du canal Espacement. */
  pitch: number;
  start: number;
  /** Rotation ajoutée à chaque anneau (degrés). */
  twist: number;
  orient: PolarOrient;
  offset_x: number;
  offset_y: number;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
}

/** Angle d'or (degrés), divergence par défaut de la disposition Fibonacci. */
export const GOLDEN = 137.50776405003785;

export interface FibonacciLayout {
  mode: 'fibonacci';
  spacing: number;
  divergence: number;
  offset_x: number;
  offset_y: number;
  orient: boolean;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
}

export interface CrossHatchLayout {
  mode: 'cross_hatch';
  line_spacing: number;
  step: number;
  angle: number;
  cross: number;
  offset_x: number;
  offset_y: number;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
}

export interface PathLayout {
  mode: 'path';
  paths: Curve[];
  spacing: number;
  rows: number;
  row_gap: number;
  orient: boolean;
  /** Pas lié à la taille (absent : libre). */
  pitch_link?: PitchLink;
  /** Source des tracés (R-036) ; absente : les tracés dessinés `paths`. */
  source?: PathSource;
}

/** Source guillochée propre à un Chemin : générateur, masque et centre,
 *  comme un calque de gravure (sans garde ni outil). */
export interface GuillocheSource {
  type: 'guilloche';
  generator: EngraveGenerator;
  mask: EngraveMask;
  /** Centre du générateur ; absent : centre du masque. */
  center?: Vec2;
}

/** Source des tracés d'un Chemin : dessinés, générateur guilloché propre,
 *  ou courbes d'un calque de gravure (qu'elles suivent en direct). */
export type PathSource = { type: 'drawn' } | GuillocheSource | { type: 'layer'; layer: number };
export type PathSourceType = PathSource['type'];

/** Le Chemin prend-il ses tracés dessinés (source absente ou `drawn`) ? */
export const pathDrawn = (l: PathLayout) => !l.source || l.source.type === 'drawn';

/** Voronoï : cellules réduites de la demi-nervure, arrondies du congé. */
export interface VoronoiLayout {
  mode: 'voronoi';
  spacing: number;
  relax: number;
  seed: number;
  /** Nervure (mm), base du canal Taille. */
  rib: number;
  fillet: number;
  /** Étirement des cellules, 1 à 5 (absent : 1, cellules rondes). */
  stretch?: number;
  /** Direction de l'étirement (degrés, absent : 0). */
  stretch_angle?: number;
}

export type FlowEnds = 'round' | 'flat';

/** Turbulence des lignes fluides : bruit qui tourne la direction de ± amplitude. */
export interface FlowTurbulence {
  /** Degrés, 0 à 90. */
  amplitude: number;
  /** Taille des motifs du bruit (mm). */
  scale: number;
  seed: number;
}

/** Ondulation des lignes fluides : variation sinusoïdale de la direction. */
export interface FlowWave {
  /** Degrés, 0 à 90. */
  amplitude: number;
  /** Longueur d'onde (mm). */
  wavelength: number;
}

/** Lignes autour d'un centre : tangentes aux cercles, tournées de `inward` vers le centre. */
export interface FlowSwirl {
  center: Vec2;
  /** Degrés, −90 à 90 (0 : cercles). */
  inward: number;
}

/** Lignes fluides : rubans le long d'un champ de directions. */
export interface FlowLayout {
  mode: 'flow';
  spacing: number;
  /** Direction de base (degrés), base du canal Angle. */
  angle: number;
  /** Largeur des rubans (mm), base du canal Taille. */
  width: number;
  ends: FlowEnds;
  turbulence?: FlowTurbulence;
  wave?: FlowWave;
  swirl?: FlowSwirl;
  /** Semis complet (absent : semis sur la transverse seulement, projets antérieurs à la v1.3). */
  fill?: boolean;
}

export type TuringPreset = 'labyrinth' | 'fingerprint' | 'spots' | 'stripes';

/** Labyrinthe de Turing : réaction-diffusion de Gray-Scott seuillée, la
 *  disposition donne la forme des perforations (ADR-0015). */
export interface TuringLayout {
  mode: 'turing';
  preset: TuringPreset;
  /** Largeur d'une bande à 50 % (mm), rayon d'une tache ; base du canal Espacement. */
  scale: number;
  /** Taux d'ouverture visé (%, dans ]0, 100[), base du canal Taille. */
  open: number;
  /** Lissage des contours (0 à 1). */
  smoothing: number;
  /** Direction des bandes (degrés), base du canal Angle (Empreinte, Bandes). */
  angle: number;
  seed: number;
}

/** Préréglages dont le canal Angle oriente les bandes. */
export const turingOriented = (p: TuringPreset) => p === 'fingerprint' || p === 'stripes';

export type VeinRoots = 'points' | 'bottom';

/** Nervures de feuille : arborescences par colonisation de l'espace,
 *  fentes effilées, une découpe par racine (ADR-0016). */
export interface VeinsLayout {
  mode: 'veins';
  /** Racines posées (`points`, sans point : milieu du bas de la zone), ou bas de la zone utile. */
  roots: VeinRoots;
  points?: Vec2[];
  /** Écart entre branches voisines, d'axe à axe (mm), base du canal Espacement. */
  spacing: number;
  /** Couverture (%, dans ]0, 100]) : part des attracteurs gardés. */
  coverage: number;
  /** Profondeur de ramification maximale (0 à 16). */
  depth: number;
  /** Largeur au tronc (mm), base du canal Taille. */
  trunk: number;
  /** Largeur aux pointes (mm). */
  tip: number;
  /** Lissage des branches (0 à 1). */
  smoothing: number;
  /** Direction de croissance privilégiée (degrés), base du canal Angle. */
  angle: number;
  /** Force de cette direction (0 à 1). */
  bias: number;
  seed: number;
}

export type TruchetTile = 'arcs' | 'diagonals';

/** Tuiles de Truchet : deux quarts de cercle (ou une diagonale) par tuile
 *  carrée, orientés au hasard ou par le canal Morphing ; chaque fente s'arrête
 *  à pont / 2 du bord de sa tuile, sans îlot (ADR-0017). */
export interface TruchetLayout {
  mode: 'truchet';
  tile: TruchetTile;
  /** Côté d'une tuile (mm). */
  side: number;
  /** Largeur des fentes (mm), base du canal Taille. */
  width: number;
  /** Pont entre les fentes de deux tuiles voisines (mm). */
  bridge: number;
  /** Part des tuiles dans l'orientation B (0 à 1), sans effet si le canal Morphing est piloté. */
  proportion: number;
  seed: number;
  angle: number;
  offset_x: number;
  offset_y: number;
}

/** Disposition scriptée : script Rhai, valeurs des curseurs qu'il déclare. */
export interface ScriptLayout {
  mode: 'script';
  source: string;
  params?: Record<string, number>;
  seed: number;
}

/** Curseur déclaré par un script. */
export interface ScriptSlider {
  name: string;
  min: number;
  max: number;
  default: number;
  value: number;
}

export type Layout =
  | GridLayout
  | MeshLayout
  | RandomLayout
  | SpiralLayout
  | ConcentricLayout
  | PolarLayout
  | FibonacciLayout
  | CrossHatchLayout
  | PathLayout
  | ContourLayout
  | VoronoiLayout
  | FlowLayout
  | TuringLayout
  | VeinsLayout
  | TruchetLayout
  | ScriptLayout;
export type LayoutMode = Layout['mode'];
export const LAYOUT_MODES: LayoutMode[] = ['grid', 'mesh', 'random', 'spiral', 'concentric', 'polar', 'fibonacci', 'cross_hatch', 'path', 'contour', 'voronoi', 'flow', 'turing', 'veins', 'truchet', 'script'];

/** La disposition donne-t-elle la forme des perforations (cellules, rubans, labyrinthe) ? */
export const shapesHoles = (l: Layout) => l.mode === 'voronoi' || l.mode === 'flow' || l.mode === 'mesh' || l.mode === 'turing' || l.mode === 'veins' || l.mode === 'truchet';

/** Valeur de base du canal Taille : nervure, largeur de ruban, taux d'ouverture (%) ou taille de la forme. */
export function baseSize(p: Project): number {
  const l = p.layout;
  return l.mode === 'voronoi' || l.mode === 'mesh' ? l.rib : l.mode === 'flow' || l.mode === 'truchet' ? l.width : l.mode === 'turing' ? l.open : l.mode === 'veins' ? l.trunk : p.shape.size;
}

/** Champ du moteur qui porte la valeur de base du canal Taille. */
export function baseSizeField(l: Layout): string {
  return l.mode === 'voronoi' || l.mode === 'mesh' ? 'layout.rib' : l.mode === 'flow' || l.mode === 'truchet' ? 'layout.width' : l.mode === 'turing' ? 'layout.open' : l.mode === 'veins' ? 'layout.trunk' : 'shape.size';
}

/** Le canal Taille est-il un taux d'ouverture en % (labyrinthe de Turing) plutôt qu'une longueur ? */
export const sizeIsPercent = (l: Layout) => l.mode === 'turing';

/** Le canal Angle agit-il ? (Pas sur les cellules du maillage ni sur les
 *  tuiles de Truchet, ni sur un labyrinthe isotrope.) */
export const followsAngle = (l: Layout) => l.mode !== 'mesh' && l.mode !== 'truchet' && (l.mode !== 'turing' || turingOriented(l.preset));

/** Valeur de base du canal Angle : direction des lignes fluides ou des bandes, sinon rotation de la forme. */
export function baseAngle(p: Project): number {
  return p.layout.mode === 'flow' || p.layout.mode === 'turing' || p.layout.mode === 'veins' ? p.layout.angle : p.shape.rotation;
}

/** Champ du moteur qui porte la valeur de base du canal Angle. */
export function baseAngleField(l: Layout): string {
  return l.mode === 'flow' || l.mode === 'turing' || l.mode === 'veins' ? 'layout.angle' : 'shape.rotation';
}

/** Dispositions qui posent des formes et ont un mode de pas. */
export type LinkableLayout = GridLayout | RandomLayout | SpiralLayout | ConcentricLayout | PolarLayout | FibonacciLayout | CrossHatchLayout | PathLayout | ContourLayout;
const LINKABLE: LayoutMode[] = ['grid', 'random', 'spiral', 'concentric', 'polar', 'fibonacci', 'cross_hatch', 'path', 'contour'];
export const isLinkable = (l: Layout): l is LinkableLayout => LINKABLE.includes(l.mode);

/** Mode de pas de la disposition (null : elle n'en a pas). */
export function pitchLink(l: Layout): PitchLink | null {
  return isLinkable(l) ? { ...FREE_PITCH, ...(l.pitch_link ?? {}) } : null;
}

/** Le pas est-il lié à la taille (proportionnel ou écart constant) ? */
export const pitchLinked = (l: Layout) => (pitchLink(l)?.mode ?? 'free') !== 'free';

/** La disposition a-t-elle une distance « entre les lignes » (pas Y de la
 *  grille carrée ou décalée, rangées des hachures, spires d'Archimède,
 *  anneaux, rangées d'un chemin ou le long du contour) ? */
export function hasAcross(l: Layout): boolean {
  switch (l.mode) {
    case 'grid':
      return l.pattern !== 'hexagonal';
    case 'spiral':
      return (l.kind ?? 'archimedean') === 'archimedean';
    case 'cross_hatch':
    case 'concentric':
    case 'path':
    case 'contour':
      return true;
    default:
      return false;
  }
}

/** Le canal Espacement agit-il ? Pas sur les dispositions qui ne le suivent
 *  pas, ni quand le pas est lié à la taille. */
export const spacingActive = (l: Layout) => baseSpacing(l) != null && !pitchLinked(l);

/** Valeur de base du canal Espacement (null : la disposition ne le suit pas). */
export function baseSpacing(l: Layout): number | null {
  if (l.mode === 'grid' || l.mode === 'cross_hatch' || l.mode === 'script' || l.mode === 'mesh' || l.mode === 'truchet') return null;
  return l.mode === 'polar' ? l.pitch : l.mode === 'turing' ? l.scale : l.spacing;
}

/** Champ du moteur qui porte la valeur de base du canal Espacement. */
export function baseSpacingField(l: Layout): string {
  return l.mode === 'polar' ? 'layout.pitch' : l.mode === 'turing' ? 'layout.scale' : 'layout.spacing';
}

export type ShapeKind =
  | { type: 'circle' }
  | { type: 'rectangle'; aspect: number; corner: number }
  | { type: 'polygon'; sides: number }
  | { type: 'star'; points: number; inner: number }
  | { type: 'slot'; aspect: number }
  | ({ type: 'custom' } & CustomShape)
  /** Anneau à ponts : largeur = taille × `width`, `bridges` ponts de `bridge` mm. */
  | { type: 'bridged_ring'; width: number; bridges: number; bridge: number }
  /** Losange : hauteur = taille × `aspect`, congé `corner` (mm). */
  | { type: 'diamond'; aspect: number; corner: number }
  /** Croix : bras de taille × `arm`, congé des coins extérieurs (mm). */
  | { type: 'cross'; arm: number; corner: number }
  /** Chevron pointé vers +X : `opening` (degrés), épaisseur taille × `thickness`, congé (mm). */
  | { type: 'chevron'; opening: number; thickness: number; corner: number }
  | { type: 'ellipse'; aspect: number }
  /** Feuille : largeur = taille × `aspect` (≤ 1), pointes arrondies de `tip` mm. */
  | { type: 'leaf'; aspect: number; tip: number };

/** Nœud d'un calque : poignées de Bézier relatives au nœud. */
export interface ShapeNode {
  at: Vec2;
  fillet?: number;
  handle_in?: Vec2 | null;
  handle_out?: Vec2 | null;
}

export type LayerRole = 'union' | 'subtract';

export type Symmetry =
  | { type: 'none' }
  | { type: 'mirror'; vertical: boolean; horizontal: boolean }
  | { type: 'radial'; count: number };

export interface ShapeLayer {
  nodes: ShapeNode[];
  role: LayerRole;
  symmetry?: Symmetry;
  /** Réponse au canal Taille : 1 suit la taille, 0 garde la taille de base. */
  response: number;
}

/** Aperçu de l'atelier : contour obtenu et contour de chaque calque, en
 *  unités de taille autour du pivot ; morceaux écartés. */
export interface ShapePreview {
  result: [number, number][];
  layers: [number, number][][];
  dropped: number;
}

/** Forme dessinée : 1 = la taille de la forme, autour du pivot. */
export interface CustomShape {
  layers: ShapeLayer[];
  pivot: Vec2;
}

export type ShapeType = ShapeKind['type'];

export interface Shape {
  kind: ShapeKind;
  size: number;
  rotation: number;
  /** Cible du canal Morphing (morphing). */
  morph?: ShapeKind | null;
  /** Dispersion trou par trou ; absente = aucune. */
  scatter?: Scatter;
}

/** Dispersion : variations aléatoires tirées trou par trou, après les canaux. */
export interface Scatter {
  /** ± part de la taille (0,2 = ± 20 %), < 1. */
  size: number;
  /** ± degrés. */
  angle: number;
  /** ± mm sur chaque axe. */
  position: number;
  seed: number;
}

export const NO_SCATTER: Scatter = { size: 0, angle: 0, position: 0, seed: 1 };

export type EdgeMode = 'center' | 'whole' | 'clip';

export interface Fabrication {
  min_size: number;
  min_bridge: number;
  /** Dépouille des parois (degrés, export STEP) ; absente = 0. */
  draft?: number;
  /** Dalles de l'export STEP : colonnes, rangées ; absent = [1, 1]. */
  tiles?: [number, number];
}

export type CullMode = 'center' | 'edge' | 'uniform';

export interface Cull {
  amount: number;
  mode: CullMode;
  seed: number;
}

export interface Influence {
  reach: number;
  target: number;
  hard_edge: boolean;
  /** Image : zones claires vers la cible ; bruit : ses creux. */
  invert?: boolean;
  /** Image, bruit : contraste (1 par défaut). */
  contrast?: number;
  /** Angle : rotation inversée de l'autre côté. */
  symmetric?: boolean;
  /** Angle : pas d'arrondi (degrés). */
  step?: number;
  /** Taille : disparition aléatoire. */
  cull?: Cull;
  /** Répétition (contrôleurs géométriques) : dégradé périodique. */
  repeat?: Repeat;
  /** Image : niveau de noir (0 à 255, 0 par défaut). */
  black?: number;
  /** Image : niveau de blanc (0 à 255, 255 par défaut). */
  white?: number;
  /** Image : gamma (> 0, 1 par défaut) ; luminance^(1/gamma). */
  gamma?: number;
  /** Image : seuil (0 à 255, 0 = désactivé). */
  threshold?: number;
  /** Image : mode Contours, épaisseur de la bande d'un contour (mm). */
  edges?: { width: number };
}

export type Wave = 'sine' | 'triangle' | 'square' | 'saw';

/** Répétition : poids = onde(distance / période + phase / 360°) × atténuation (sans atténuation si `everywhere`). */
export interface Repeat {
  period: number;
  wave?: Wave;
  phase?: number;
  everywhere?: boolean;
}

export interface Raster {
  width: number;
  height: number;
  /** Luminance (octets, ligne du haut d'abord) en base64. */
  luma: string;
}

export type CtrlGeometry =
  | { type: 'point'; at: Vec2 }
  | { type: 'line'; a: Vec2; b: Vec2 }
  | ({ type: 'curve' } & Curve)
  | { type: 'circle'; center: Vec2; radius: number }
  | { type: 'ellipse'; center: Vec2; rx: number; ry: number; angle: number }
  | { type: 'polygon'; center: Vec2; radius: number; sides: number; angle: number }
  | { type: 'image'; at: Vec2; width: number; height: number; raster: Raster }
  /** Bruit lissé sur toute la plaque, sans portée : taille des motifs (mm), octaves (1 à 6), graine, décalage (mm). */
  | { type: 'noise'; scale: number; octaves: number; seed: number; offset?: Vec2 }
  /** Rectangle (zones réservées seulement). */
  | { type: 'rect'; center: Vec2; width: number; height: number; corner: number }
  /** Disque ou anneau (cadran d'un calque de gravure) : rayon extérieur, rayon intérieur (0 : disque). */
  | { type: 'ring'; center: Vec2; radius: number; inner: number };

export type GeometryType = CtrlGeometry['type'];

export type Channel = 'size' | 'spacing' | 'angle' | 'morph';
export const CHANNELS: Channel[] = ['size', 'spacing', 'angle', 'morph'];

/** Onglet du canevas : un canal, les tracés de la disposition Chemin, les
 *  éléments de plaque ou les masques de la gravure. */
export type Tab = Channel | 'path' | 'plate' | 'engrave';

export type Side = 'both' | 'left' | 'right';

export interface Controller {
  id: number;
  /** Nom donné par l'utilisateur (R-048) ; absent : « Point 1 »… */
  name?: string;
  geometry: CtrlGeometry;
  side?: Side;
  extend?: boolean;
  fill?: boolean;
  size?: Influence;
  spacing?: Influence;
  angle?: Influence;
  morph?: Influence;
}

export interface Project {
  format: 'fabvents.project';
  version: number;
  name: string;
  plate: Plate;
  /** Perforer la plaque (R-038) ; absent : vrai. Faux : aucune perforation,
   *  seulement la gravure ; disposition et forme gardées telles quelles. */
  perforate?: boolean;
  layout: Layout;
  shape: Shape;
  edge: EdgeMode;
  fabrication: Fabrication;
  controllers: Controller[];
  features?: Feature[];
  /** Couche de gravure (R-033) ; absente : aucune gravure. */
  engraving?: Engraving;
}

// ---- Gravure

/** Vagues : y = k·d + A·sin(2πx / λ + k·α), tournées de l'angle. */
export interface Waves {
  spacing: number;
  amplitude: number;
  wavelength: number;
  phase: number;
  angle: number;
  /** Distorsion par un bruit lisse (R-050) ; absente : vagues régulières. */
  distortion?: Distortion;
}

/** Distorsion des vagues (R-050) : déplacement perpendiculaire aux lignes,
 *  jamais au-delà de l'intensité ; les lignes ne se croisent jamais. */
export interface Distortion {
  /** Déplacement maximal (mm). */
  intensity: number;
  /** Taille des ondulations du bruit (mm). */
  scale: number;
  /** Détails : octaves du bruit, 1 à 4. */
  octaves: number;
  seed: number;
}

/** Distorsion posée quand l'intensité quitte 0 (échelle : un tiers du masque). */
export const DISTORTION_DEFAULT: Omit<Distortion, 'intensity'> = { scale: 40, octaves: 2, seed: 1 };

export type TruchetSymmetry = 'none' | 'horizontal' | 'vertical' | 'both';

/** Truchet gravé (R-051) : quarts de cercle (ou diagonales) de tuiles
 *  carrées, raccordés en traits continus. */
export interface EngraveTruchet {
  tile: TruchetTile;
  side: number;
  angle: number;
  offset_x: number;
  offset_y: number;
  /** Part des tuiles dans l'orientation B (0 à 1). */
  proportion: number;
  seed: number;
  /** Absente : aucune. */
  symmetry?: TruchetSymmetry;
  /** Bord fermé (R-052) : tuiles entières seulement, extrémités du bord
   *  refermées deux par deux. Absent : réseau coupé par le masque. */
  closed_edge?: boolean;
  /** Ajuster au masque (R-052) : réseau centré, côté adapté pour un nombre
   *  entier de tuiles (côté réel : `report.engraving.tiles`). */
  fit_mask?: boolean;
}

/** Options booléennes d'un générateur (absentes quand elles sont fausses). */
export type GeneratorFlag = 'golden' | 'counter' | 'closed_edge' | 'fit_mask';

/** Réseau d'un Truchet ajusté au masque (R-052), donné par le moteur. */
export interface TileFit {
  /** Côté réel des tuiles (mm). */
  side: number;
  columns: number;
  rows: number;
}

/** Rosette : r = R₀ + k·d + A_k·sin(nθ + kα) + A₂_k·sin(m(nθ + kα)). */
export interface Rosette {
  lobes: number;
  radius: number;
  spacing: number;
  amplitude: number;
  phase: number;
  /** Amortissement vers le centre (0 à 1). */
  damping: number;
  /** Amplitude de la seconde harmonique (mm). */
  harmonic: number;
  /** Rang de la seconde harmonique. */
  rank: number;
}

/** Grain d'orge : r = R₀ + k·d ± A·sin(nθ + kα). */
export interface Barleycorn {
  lobes: number;
  radius: number;
  spacing: number;
  amplitude: number;
  phase: number;
}

/** Moiré : deux familles de n et n + s lobes. */
export interface Moire {
  lobes: number;
  symmetry: number;
  radius: number;
  spacing: number;
  amplitude: number;
  phase: number;
}

/** Rose des vents : r = R₀ + k·d + A·|cos(n(θ − rotation))|^p. */
export interface Compass {
  lobes: number;
  radius: number;
  spacing: number;
  amplitude: number;
  sharpness: number;
  rotation: number;
}

/** Soleil : N rayons, torsion et ondulation. */
export interface Sunburst {
  rays: number;
  radius: number;
  twist: number;
  amplitude: number;
  wavelength: number;
  rotation: number;
}

export type SpiralsKind = 'archimedean' | 'logarithmic';

/** Spirales d'Archimède ou logarithmiques. */
export interface Spirals {
  kind: SpiralsKind;
  arms: number;
  radius: number;
  pitch: number;
  growth: number;
  /** Absent : faux. */
  golden?: boolean;
  amplitude: number;
  lobes: number;
  /** Absent : faux. */
  counter?: boolean;
  rotation: number;
}

/** Spirographe : hypotrochoïde ou épitrochoïde de rapport P / Q. */
export interface Spirograph {
  kind: 'hypo' | 'epi';
  p: number;
  q: number;
  pen: number;
  radius: number;
  copies: number;
  shrink: number;
  turn: number;
  rotation: number;
}

/** Clous de Paris : deux familles de droites croisées. */
export interface Hobnail {
  cell: 'square' | 'diamond';
  spacing: number;
  angle: number;
  rotation: number;
}

export type EngraveGenerator =
  | ({ type: 'waves' } & Waves)
  | ({ type: 'rosette' } & Rosette)
  | ({ type: 'barleycorn' } & Barleycorn)
  | ({ type: 'moire' } & Moire)
  | ({ type: 'compass' } & Compass)
  | ({ type: 'sunburst' } & Sunburst)
  | ({ type: 'spirals' } & Spirals)
  | ({ type: 'spirograph' } & Spirograph)
  | ({ type: 'hobnail' } & Hobnail)
  | ({ type: 'truchet' } & EngraveTruchet);
export type GeneratorType = EngraveGenerator['type'];

/** Générateurs, dans l'ordre d'affichage (celui du moteur). */
export const GENERATOR_TYPES: GeneratorType[] = ['waves', 'rosette', 'barleycorn', 'moire', 'compass', 'sunburst', 'spirals', 'spirograph', 'hobnail', 'truchet'];

export type EngraveMask =
  | { type: 'zone' }
  | { type: 'dial'; center: Vec2; outer: number; inner: number }
  | ({ type: 'curve' } & Curve);
export type MaskType = EngraveMask['type'];

export interface EngraveLayer {
  id: number;
  generator: EngraveGenerator;
  mask: EngraveMask;
  /** Absent : visible. */
  visible?: boolean;
  /** Garde autour des perforations, fixations et zones réservées (mm). */
  guard: number;
  /** Épaisseur de l'outil (mm). */
  tool: number;
  /** Centre du générateur ; absent : centre du masque. */
  center?: Vec2;
  /** Canaux des contrôleurs que suivent les traits (R-035) ; absent : aucun.
   *  Un canal faux est absent du fichier. */
  follow?: EngraveFollow;
  /** Second générateur du mélange (canal Morphing), même nature de traits. */
  blend?: EngraveGenerator;
}

/** Canaux suivis par un calque de gravure : Taille → amplitude, Espacement
 *  → écart, Angle → déphasage, Forme → mélange avec le second générateur. */
export type EngraveFollow = Partial<Record<Channel, true>>;

/** Nature des traits d'un générateur (ce qui se module et se mélange). */
export type GeneratorNature = 'lines' | 'rings' | 'rays' | 'arms' | 'figure' | 'tiles';

export function generatorNature(g: GeneratorType): GeneratorNature {
  if (g === 'waves' || g === 'hobnail') return 'lines';
  if (g === 'truchet') return 'tiles';
  if (g === 'sunburst') return 'rays';
  if (g === 'spirals') return 'arms';
  if (g === 'spirograph') return 'figure';
  return 'rings';
}

/** Le générateur sait-il suivre le canal (comme `Generator::follows` du
 *  moteur) ? Écart et mélange : lignes et anneaux ; clous de Paris : ni
 *  amplitude ni phase ; spirographe : pas de phase. */
export function generatorFollows(g: GeneratorType, ch: Channel): boolean {
  // Truchet (R-051) : la Forme oriente les tuiles, rien d'autre.
  if (g === 'truchet') return ch === 'morph';
  if (g === 'hobnail' && (ch === 'size' || ch === 'angle')) return false;
  if (g === 'spirograph' && ch === 'angle') return false;
  if (ch === 'spacing' || ch === 'morph') return ['lines', 'rings'].includes(generatorNature(g));
  return true;
}

export interface Engraving {
  layers: EngraveLayer[];
  /** Avance (mm/min). */
  feed: number;
  /** Tolérance de simplification (mm). */
  tolerance: number;
}

export const ENGRAVING_DEFAULT: Engraving = { layers: [], feed: 1000, tolerance: 0.005 };
export const WAVES_DEFAULT: EngraveGenerator = { type: 'waves', spacing: 1, amplitude: 0.5, wavelength: 8, phase: 0, angle: 0 };

/** Mesures de la gravure (calques visibles). */
export interface EngraveMetrics {
  layers: number;
  strokes: number;
  /** Longueur gravée (mm). */
  length: number;
  /** Déplacements à vide (mm). */
  travel: number;
  feed: number;
  /** Temps estimé (s). */
  time: number;
}

export type Severity = 'error' | 'warning' | 'info';

export interface Issue {
  code: string;
  severity: Severity;
  field?: string;
  value?: number;
  count?: number;
  /** Précision libre (erreur d'un script). */
  detail?: string;
}

export interface Metrics {
  holes: number;
  plate_area: number;
  open_area: number;
  open_ratio: number;
  size_min: number | null;
  size_max: number | null;
  bridge_min: number | null;
  bridge_search: number;
  overlaps: number;
  thin_bridges: number;
  islands: number;
}

export interface Stats {
  seeds: number;
  removed_edge: number;
  removed_small: number;
  removed_cull: number;
  removed_feature: number;
  merged: number;
  shape_dropped: number;
  /** Cellules du maillage ramenées à leur cercle inscrit (congé trop grand). */
  fillet_limited: number;
  /** Fentes de Truchet retirées, trop larges pour leur tuile. */
  too_wide: number;
}

export interface Report {
  metrics: Metrics;
  stats: Stats;
  issues: Issue[];
  stages: boolean[];
  /** Empreinte de la géométrie (au micromètre), identique en natif. */
  fingerprint?: string;
  /** Curseurs d'une disposition scriptée. */
  sliders?: ScriptSlider[];
  /** Gravure : mesures et empreinte des traits. */
  /** `lines` : nombre de lignes de chaque calque de vagues sur son masque,
   *  par identifiant de calque (R-050) ; `tiles` : réseau de chaque calque
   *  Truchet ajusté au masque (R-052). */
  engraving?: { metrics: EngraveMetrics; fingerprint: string; recomputed: boolean; lines?: Record<string, number>; tiles?: Record<string, TileFit> };
}

/** Géométrie calculée par le moteur, prête à dessiner. */
export interface FrameData {
  circles: Float64Array;
  polyPoints: Float64Array;
  polyOffsets: Uint32Array;
  outline: Float64Array;
  /** Contours de la zone perforable. */
  zonePoints: Float64Array;
  zoneOffsets: Uint32Array;
  /** Perforations en cause pour l'export STEP (dépouille). */
  alertPoints: Float64Array;
  alertOffsets: Uint32Array;
  /** Coupes des dalles : nombre de coupes en x, puis les x, puis les y. */
  tileCuts: Float64Array;
  /** Traits gravés dans l'ordre de gravure : points, début de chaque trait
   *  (plus la fin), calque (indice) et fermeture de chaque trait. */
  engravePoints: Float64Array;
  engraveOffsets: Uint32Array;
  engraveLayers: Uint32Array;
  engraveClosed: Uint8Array;
  report: Report;
  ms: number;
}

export type Tool = 'select' | 'hand' | 'point' | 'line' | 'curve' | 'ruler';

/** Tailles des gabarits de grille de ventilateur (mm). */
export const FAN_SIZES = [40, 60, 80, 92, 120, 140];

/** Contour importé (SVG, DXF). */
export interface ImportedOutline {
  outer: Vec2[];
  inner: Vec2[][];
  width: number;
  height: number;
}
