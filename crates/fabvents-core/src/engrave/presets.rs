//! Préréglages de la couche de gravure (R-034) : une vingtaine de
//! générateurs guillochés prêts à l'emploi, et un tirage au hasard
//! reproductible. Chacun est construit pour le masque du calque auquel on
//! l'applique : les rayons partent du bord intérieur du masque vu du
//! centre, les figures (spirographe) remplissent son rayon utile, et les
//! écarts suivent la largeur de la bande à graver, amortie (racine carrée
//! du rapport à un cadran de 20 mm de rayon), pour qu'un petit cadran
//! garde des traits distincts et qu'un grand panneau ne devienne pas
//! grossier.
//!
//! Les identifiants sont stables (CLI, MCP, textes de l'interface
//! `engrave.presets.<id>`) ; titre et description, en français, servent à
//! la ligne de commande et au serveur MCP.

use super::generate::GenFrame;
use super::region;
use crate::geom::Vec2;
use crate::project::*;
use crate::rng::Rng;

/// Rayon de la bande de référence (mm) : cadran de 20 mm de rayon.
const REF_BAND: f64 = 20.0;

/// Ce qu'un préréglage sait du masque, vu du centre du générateur.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    /// Distance du centre au masque (0 si le centre est dedans).
    pub r_in: f64,
    /// Rayon utile : rayon extérieur d'un cadran, demi-côté le plus court
    /// de la boîte d'un autre masque.
    pub outer: f64,
    /// Distance du centre au point du masque le plus éloigné.
    pub r_out: f64,
    /// Unité des écarts (mm) : 0,5 mm sur un cadran de 20 mm de rayon.
    pub unit: f64,
}

impl Fit {
    /// Adaptation au masque du calque sur la plaque (à défaut d'un masque
    /// sur la plaque : la plaque entière vue de son centre).
    pub fn of(layer: &EngraveLayer, plate: &Plate) -> Fit {
        let base = region::mask(&layer.mask, plate);
        let (r_in, r_out, outer) = match GenFrame::of(&base, &layer.mask, layer.center) {
            Some(f) => {
                let outer = match layer.mask {
                    EngraveMask::Dial { outer, .. } => outer,
                    _ => (f.max.x - f.min.x).min(f.max.y - f.min.y) / 2.0,
                };
                (f.r_in, f.r_out, outer.min(f.r_out).max(f.r_in))
            }
            None => {
                let e = plate.extent();
                (0.0, e.length() / 2.0, e.x.min(e.y) / 2.0)
            }
        };
        let band = (outer - r_in).max(1.0);
        let unit = round2(0.5 * (band / REF_BAND).sqrt().clamp(0.4, 3.0));
        Fit {
            r_in,
            outer,
            r_out,
            unit,
        }
    }

    /// Adaptation à la source guillochée d'un Chemin (R-036) : masque et
    /// centre comme pour un calque, mais l'unité d'écart vaut l'espacement
    /// des perforations le long du tracé (`spacing`, mm) : les courbes d'un
    /// préréglage, à une ou deux unités l'une de l'autre, donnent des
    /// rangées de trous espacées comme les trous.
    pub fn for_holes(layer: &EngraveLayer, plate: &Plate, spacing: f64) -> Fit {
        let mut f = Fit::of(layer, plate);
        if spacing.is_finite() && spacing > 0.0 {
            f.unit = round2(spacing).max(0.01);
        }
        f
    }

    /// `n` unités d'écart, au centième.
    fn u(&self, n: f64) -> f64 {
        round2(n * self.unit)
    }

    /// Rayon de départ des traits rayonnants : juste au-delà du bord
    /// intérieur, ou à `n` unités du centre.
    fn start(&self, n: f64) -> f64 {
        if self.r_in > 0.0 {
            round2(self.r_in + self.u(0.5))
        } else {
            self.u(n)
        }
    }
}

/// Rayon de départ d'une famille à `n` lobes : au moins là où un lobe
/// mesure deux unités d'écart le long du cercle (plus près du centre, les
/// lobes se resserrent jusqu'à se confondre), sans dépasser la moitié du
/// rayon utile.
fn lobed_start(f: &Fit, n: u32) -> f64 {
    let lobes = round2(n as f64 * f.unit / std::f64::consts::PI);
    f.start(1.0).max(lobes.min(0.5 * f.outer))
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Un préréglage de gravure.
pub struct Preset {
    /// Identifiant stable.
    pub id: &'static str,
    /// Titre court (français ; l'interface a ses propres textes).
    pub title: &'static str,
    /// Description en une ligne (français).
    pub description: &'static str,
    build: fn(&Fit) -> Generator,
}

impl Preset {
    /// Générateur construit pour le masque du calque.
    pub fn generator(&self, layer: &EngraveLayer, plate: &Plate) -> Generator {
        self.build(&Fit::of(layer, plate))
    }

    /// Générateur construit pour une adaptation donnée.
    pub fn build(&self, fit: &Fit) -> Generator {
        (self.build)(fit)
    }
}

/// Préréglage par identifiant.
pub fn find(id: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.id == id)
}

/// Rayon de départ d'un soleil : les rayons y sont à 0,25 mm au moins les
/// uns des autres.
fn sun_start(f: &Fit, rays: u32) -> f64 {
    round2(f.r_in.max(rays as f64 * 0.25 / std::f64::consts::TAU))
}

fn rosette(f: &Fit, lobes: u32, spacing: f64, amplitude: f64, phase: f64, damping: f64) -> Rosette {
    Rosette {
        lobes,
        radius: lobed_start(f, lobes),
        spacing: f.u(spacing),
        amplitude: f.u(amplitude),
        phase,
        damping,
        harmonic: 0.0,
        rank: 3,
    }
}

fn moire(f: &Fit, symmetry: u32) -> Generator {
    Generator::Moire(Moire {
        lobes: 24,
        symmetry,
        radius: round2(f.r_in.max(0.15 * f.outer)),
        spacing: f.u(1.4),
        amplitude: f.u(0.55),
        phase: 0.0,
    })
}

fn hobnail(f: &Fit, cell: HobnailCell, spacing: f64, angle: f64, rotation: f64) -> Generator {
    Generator::Hobnail(Hobnail {
        cell,
        spacing: f.u(spacing),
        angle,
        rotation,
    })
}

/// Sels des suites de tirage de la distorsion et du Truchet.
const DISTORTION_SALT: u64 = 0xD157_0000_0000_0050;
const TRUCHET_SALT: u64 = 0x7C4E_0000_0000_0051;

/// Vagues distordues (R-050) : écart, amplitude et longueur d'onde en
/// unités ; intensité et échelle du bruit en part du rayon utile (le
/// dessin garde ses proportions d'un cadran à un panneau).
#[allow(clippy::too_many_arguments)]
fn distorted(
    f: &Fit,
    spacing: f64,
    amplitude: f64,
    wavelength: f64,
    phase: f64,
    intensity: f64,
    scale: f64,
    octaves: u32,
    seed: u64,
) -> Generator {
    Generator::Waves(Waves {
        spacing: f.u(spacing),
        amplitude: f.u(amplitude),
        wavelength: f.u(wavelength),
        phase,
        angle: 0.0,
        distortion: Some(Distortion {
            intensity: round2(intensity * f.outer),
            scale: round2((scale * f.outer).max(1.0)),
            octaves,
            seed,
        }),
    })
}

/// Truchet gravé (R-051) : côté en unités d'écart ; bord fermé (R-052).
fn truchet(f: &Fit, side: f64, proportion: f64, seed: u64, symmetry: TruchetSymmetry) -> Generator {
    Generator::Truchet(EngraveTruchet {
        tile: TruchetTile::Arcs,
        side: f.u(side),
        angle: 0.0,
        offset_x: 0.0,
        offset_y: 0.0,
        proportion,
        seed,
        symmetry,
        closed_edge: true,
        fit_mask: false,
    })
}

/// Préréglages, dans l'ordre d'affichage.
pub static PRESETS: [Preset; 26] = [
    Preset {
        id: "barleycorn_medallion",
        title: "Médaillon grain d'orge",
        description:
            "Deux familles d'ondes opposées à 36 lobes : les grains d'orge des fonds de cadran.",
        build: |f| {
            Generator::Barleycorn(Barleycorn {
                lobes: 36,
                radius: lobed_start(f, 36),
                spacing: f.u(1.2),
                amplitude: f.u(0.45),
                phase: 0.0,
            })
        },
    },
    Preset {
        id: "minute_ring",
        title: "Couronne des minutes",
        description: "Rosette fine à 60 lobes, une ondulation par minute.",
        build: |f| Generator::Rosette(rosette(f, 60, 0.8, 0.3, 0.0, 0.0)),
    },
    Preset {
        id: "hour_rosette",
        title: "Rosette des heures",
        description: "Douze lobes qui tournent légèrement d'un cercle au suivant.",
        build: |f| Generator::Rosette(rosette(f, 12, 1.0, 1.2, 4.0, 0.5)),
    },
    Preset {
        id: "damped_rosette",
        title: "Rosace amortie",
        description: "Dix-huit lobes, seconde harmonique, ondulation qui s'éteint vers le centre.",
        build: |f| {
            let mut r = rosette(f, 18, 1.0, 2.0, 0.0, 1.0);
            r.harmonic = f.u(0.5);
            r.rank = 3;
            Generator::Rosette(r)
        },
    },
    Preset {
        id: "sunburst",
        title: "Soleil",
        description: "Cent vingt rayons droits depuis le centre : le soleillé des cadrans.",
        build: |f| {
            Generator::Sunburst(Sunburst {
                rays: 120,
                radius: sun_start(f, 120),
                twist: 0.0,
                amplitude: 0.0,
                wavelength: f.u(6.0),
                rotation: 0.0,
            })
        },
    },
    Preset {
        id: "twisted_sun",
        title: "Soleil tourbillon",
        description: "Quatre-vingt-dix rayons tordus en spirale d'un quart de tour.",
        build: |f| {
            Generator::Sunburst(Sunburst {
                rays: 90,
                radius: sun_start(f, 90),
                twist: 90.0,
                amplitude: 0.0,
                wavelength: f.u(6.0),
                rotation: 0.0,
            })
        },
    },
    Preset {
        id: "wavy_sun",
        title: "Soleil ondulé",
        description: "Soixante-douze rayons ondulés, comme une flamme.",
        build: |f| {
            Generator::Sunburst(Sunburst {
                rays: 72,
                radius: sun_start(f, 72),
                twist: 0.0,
                amplitude: f.u(0.5),
                wavelength: f.u(5.0),
                rotation: 0.0,
            })
        },
    },
    Preset {
        id: "golden_spiral",
        title: "Spirale dorée",
        description:
            "Douze spirales logarithmiques au nombre d'or (rayon × φ à chaque quart de tour).",
        build: |f| {
            Generator::Spirals(Spirals {
                kind: SpiralKind::Logarithmic,
                arms: 12,
                radius: f.start(1.0),
                golden: true,
                ..Spirals::default()
            })
        },
    },
    Preset {
        id: "sunflower",
        title: "Tournesol",
        description:
            "Treize spirales dorées dans chaque sens, croisées comme les graines d'un tournesol.",
        build: |f| {
            Generator::Spirals(Spirals {
                kind: SpiralKind::Logarithmic,
                arms: 13,
                radius: f.start(2.0),
                golden: true,
                counter: true,
                ..Spirals::default()
            })
        },
    },
    Preset {
        id: "archimedes",
        title: "Spirale d'Archimède",
        description: "Une seule spirale à pas constant, comme le sillon d'un disque.",
        build: |f| {
            Generator::Spirals(Spirals {
                kind: SpiralKind::Archimedean,
                arms: 1,
                radius: f.start(0.0),
                pitch: f.u(1.2),
                ..Spirals::default()
            })
        },
    },
    Preset {
        id: "wavy_spiral",
        title: "Spirale ondulée",
        description: "Trois spirales d'Archimède entrelacées, ondulées de 24 lobes par tour.",
        build: |f| {
            Generator::Spirals(Spirals {
                kind: SpiralKind::Archimedean,
                arms: 3,
                radius: f.start(0.0),
                pitch: f.u(4.5),
                amplitude: f.u(0.3),
                lobes: 24,
                ..Spirals::default()
            })
        },
    },
    Preset {
        id: "spirograph_10_3",
        title: "Spirographe 10:3",
        description: "Hypotrochoïde de rapport 10 / 3, en 24 copies qui se resserrent en tournant.",
        build: |f| {
            let radius = round2(0.97 * f.outer);
            Generator::Spirograph(Spirograph {
                kind: Trochoid::Hypo,
                p: 10,
                q: 3,
                pen: 0.85,
                radius,
                copies: 24,
                shrink: round2(0.6 * (radius - f.r_in) / 24.0),
                turn: 7.5,
                rotation: 0.0,
            })
        },
    },
    Preset {
        id: "spirograph_crown",
        title: "Couronne épicycloïdale",
        description:
            "Épitrochoïde de rapport 12 / 5 en six copies tournées : une couronne de boucles.",
        build: |f| {
            Generator::Spirograph(Spirograph {
                kind: Trochoid::Epi,
                p: 12,
                q: 5,
                pen: 0.6,
                radius: round2(0.97 * f.outer),
                copies: 6,
                shrink: 0.0,
                turn: 5.0,
                rotation: 0.0,
            })
        },
    },
    Preset {
        id: "clous_de_paris",
        title: "Clous de Paris",
        description: "Quadrillage croisé à 45° : les pyramides des boîtiers et des lunettes.",
        build: |f| hobnail(f, HobnailCell::Square, 2.4, 60.0, 45.0),
    },
    Preset {
        id: "tapestry",
        title: "Tapisserie",
        description: "Petits carrés droits et serrés, la « petite tapisserie » des cadrans.",
        build: |f| hobnail(f, HobnailCell::Square, 1.2, 60.0, 0.0),
    },
    Preset {
        id: "diamonds",
        title: "Losanges",
        description: "Deux familles de droites à 60° : des losanges verticaux.",
        build: |f| hobnail(f, HobnailCell::Diamond, 2.0, 60.0, 60.0),
    },
    Preset {
        id: "moire_2",
        title: "Moiré à 2 symétries",
        description: "Deux familles de 24 et 26 lobes : deux pétales de battement.",
        build: |f| moire(f, 2),
    },
    Preset {
        id: "moire_3",
        title: "Moiré à 3 symétries",
        description: "Deux familles de 24 et 27 lobes : trois pétales de battement.",
        build: |f| moire(f, 3),
    },
    Preset {
        id: "moire_4",
        title: "Moiré à 4 symétries",
        description: "Deux familles de 24 et 28 lobes : quatre pétales de battement.",
        build: |f| moire(f, 4),
    },
    Preset {
        id: "compass_rose",
        title: "Rose des vents",
        description: "Seize pointes fines (n = 8), cercles après cercles.",
        build: |f| {
            Generator::Compass(Compass {
                lobes: 8,
                radius: f.start(1.0),
                spacing: f.u(1.5),
                amplitude: f.u(4.0),
                sharpness: 4.0,
                rotation: 0.0,
            })
        },
    },
    Preset {
        id: "contour_lines",
        title: "Courbes de niveau",
        description: "Lignes parallèles déformées par un bruit ample : une carte topographique.",
        build: |f| distorted(f, 1.6, 0.0, 16.0, 0.0, 0.25, 0.85, 2, 1),
    },
    Preset {
        id: "fabric",
        title: "Tissu",
        description: "Lignes serrées, fine ondulation et bruit détaillé : un tissu froissé.",
        build: |f| distorted(f, 1.2, 0.25, 5.0, 0.0, 0.055, 0.35, 3, 3),
    },
    Preset {
        id: "dunes",
        title: "Dunes",
        description: "Longues ondulations que le vent déforme lentement.",
        build: |f| distorted(f, 1.8, 1.2, 40.0, 12.0, 0.25, 1.4, 1, 5),
    },
    Preset {
        id: "truchet_maze",
        title: "Labyrinthe de Truchet",
        description: "Quarts de cercle tirés au hasard : boucles et méandres continus.",
        build: |f| truchet(f, 8.0, 0.5, 1, TruchetSymmetry::None),
    },
    Preset {
        id: "regular_meanders",
        title: "Méandres réguliers",
        description: "Toutes les tuiles dans le même sens : des vagues en diagonale.",
        build: |f| truchet(f, 8.0, 0.0, 1, TruchetSymmetry::None),
    },
    Preset {
        id: "mirror_truchet",
        title: "Truchet miroir",
        description: "Tirage reflété autour des deux axes : un labyrinthe symétrique.",
        build: |f| truchet(f, 7.0, 0.5, 4, TruchetSymmetry::Both),
    },
];

/// Préréglage de départ de chaque générateur, quand on en change.
pub fn starter(kind: &str) -> Option<&'static Preset> {
    let id = match kind {
        "waves" => return None,
        "rosette" => "hour_rosette",
        "barleycorn" => "barleycorn_medallion",
        "moire" => "moire_3",
        "compass" => "compass_rose",
        "sunburst" => "sunburst",
        "spirals" => "wavy_spiral",
        "spirograph" => "spirograph_10_3",
        "hobnail" => "clous_de_paris",
        "truchet" => "truchet_maze",
        _ => return None,
    };
    find(id)
}

/// Générateur `kind` (`"rosette"`…) aux réglages de départ adaptés au
/// masque du calque ; `None` si le nom est inconnu.
pub fn for_kind(kind: &str, layer: &EngraveLayer, plate: &Plate) -> Option<Generator> {
    for_kind_fit(kind, &Fit::of(layer, plate))
}

/// [`for_kind`] pour une adaptation donnée.
pub fn for_kind_fit(kind: &str, f: &Fit) -> Option<Generator> {
    if kind == "waves" {
        return Some(Generator::Waves(Waves {
            spacing: f.u(2.0),
            amplitude: f.u(0.6),
            wavelength: f.u(16.0),
            phase: 0.0,
            angle: 0.0,
            distortion: None,
        }));
    }
    starter(kind).map(|p| p.build(f))
}

/// Tirage au hasard de réglages plausibles pour le masque du calque : même
/// graine, même calque et même plaque → même générateur.
pub fn random(seed: u64, layer: &EngraveLayer, plate: &Plate) -> Generator {
    random_fit(seed, &Fit::of(layer, plate))
}

/// [`random`] pour une adaptation donnée.
pub fn random_fit(seed: u64, f: &Fit) -> Generator {
    let f = *f;
    let mut r = Rng::new(seed);
    // Entier dans [a, b].
    let int = |r: &mut Rng, a: u32, b: u32| a + (r.next_u64() % (b - a + 1) as u64) as u32;
    let s = |r: &mut Rng, a: f64, b: f64| round2(f.unit * r.range(a, b));
    let deg = |r: &mut Rng, a: f64, b: f64| r.range(a, b).round();
    // Truchet (R-051) : tiré d'une suite à part, une fois sur dix ; sinon
    // les générateurs d'avant, aux mêmes réglages pour une même graine.
    let mut q = Rng::new(seed ^ TRUCHET_SALT);
    if q.unit() < 0.1 {
        let symmetry = match int(&mut q, 0, 5) {
            0 => TruchetSymmetry::Horizontal,
            1 => TruchetSymmetry::Vertical,
            2 => TruchetSymmetry::Both,
            _ => TruchetSymmetry::None,
        };
        return Generator::Truchet(EngraveTruchet {
            tile: if q.unit() < 0.8 {
                TruchetTile::Arcs
            } else {
                TruchetTile::Diagonals
            },
            side: round2(f.unit * q.range(5.0, 14.0)),
            angle: if q.unit() < 0.3 { 45.0 } else { 0.0 },
            offset_x: 0.0,
            offset_y: 0.0,
            proportion: round2(q.range(0.2, 0.8)),
            seed: q.next_u64() % 100_000,
            symmetry,
            closed_edge: true,
            fit_mask: false,
        });
    }
    let kind = int(&mut r, 0, GENERATORS.len() as u32 - 2) as usize;
    match GENERATORS[kind] {
        "waves" => {
            // Distorsion (R-050) : tirée d'une suite à part, pour garder les
            // autres réglages des graines d'avant.
            let mut q = Rng::new(seed ^ DISTORTION_SALT);
            let distortion = (q.unit() < 0.6).then(|| Distortion {
                intensity: round2(f.outer * q.range(0.03, 0.3)),
                scale: round2((f.outer * q.range(0.3, 1.2)).max(1.0)),
                octaves: int(&mut q, 1, 3),
                seed: q.next_u64() % 100_000,
            });
            Generator::Waves(Waves {
                spacing: s(&mut r, 0.8, 2.4),
                amplitude: s(&mut r, 0.0, 1.5),
                wavelength: s(&mut r, 6.0, 24.0),
                phase: deg(&mut r, 0.0, 30.0),
                angle: deg(&mut r, 0.0, 180.0),
                distortion,
            })
        }
        "rosette" => {
            let spacing = s(&mut r, 0.7, 1.6);
            let harmonic = if r.unit() < 0.4 {
                s(&mut r, 0.2, 0.8)
            } else {
                0.0
            };
            let lobes = int(&mut r, 6, 72);
            Generator::Rosette(Rosette {
                lobes,
                radius: lobed_start(&f, lobes),
                spacing,
                amplitude: s(&mut r, 0.2, 2.0),
                phase: deg(&mut r, 0.0, 12.0),
                damping: round2(r.range(0.0, 1.0)),
                harmonic,
                rank: int(&mut r, 2, 5),
            })
        }
        "barleycorn" => {
            let lobes = int(&mut r, 12, 60);
            Generator::Barleycorn(Barleycorn {
                lobes,
                radius: lobed_start(&f, lobes),
                spacing: s(&mut r, 0.8, 1.8),
                amplitude: s(&mut r, 0.3, 0.9),
                phase: deg(&mut r, 0.0, 10.0),
            })
        }
        "moire" => Generator::Moire(Moire {
            lobes: int(&mut r, 12, 48),
            symmetry: int(&mut r, 1, 4),
            radius: round2(f.r_in.max(r.range(0.05, 0.3) * f.outer)),
            spacing: s(&mut r, 0.9, 1.8),
            amplitude: s(&mut r, 0.4, 1.2),
            phase: 0.0,
        }),
        "compass" => Generator::Compass(Compass {
            lobes: int(&mut r, 3, 16),
            radius: f.start(1.0),
            spacing: s(&mut r, 0.9, 2.0),
            amplitude: s(&mut r, 1.0, 5.0),
            sharpness: round2(r.range(1.0, 8.0)),
            rotation: deg(&mut r, 0.0, 45.0),
        }),
        "sunburst" => {
            let rays = int(&mut r, 36, 180);
            let wavy = r.unit() < 0.5;
            Generator::Sunburst(Sunburst {
                rays,
                radius: sun_start(&f, rays),
                twist: if r.unit() < 0.5 {
                    deg(&mut r, -120.0, 120.0)
                } else {
                    0.0
                },
                amplitude: if wavy { s(&mut r, 0.2, 0.8) } else { 0.0 },
                wavelength: s(&mut r, 3.0, 10.0),
                rotation: 0.0,
            })
        }
        "spirals" => {
            let log = r.unit() < 0.5;
            let lobes = int(&mut r, 6, 36);
            Generator::Spirals(Spirals {
                kind: if log {
                    SpiralKind::Logarithmic
                } else {
                    SpiralKind::Archimedean
                },
                arms: int(&mut r, 1, 21),
                radius: f.start(1.0),
                pitch: s(&mut r, 2.0, 12.0),
                growth: round2(r.range(1.5, 6.0)),
                golden: log && r.unit() < 0.4,
                amplitude: if r.unit() < 0.4 {
                    s(&mut r, 0.1, 0.5)
                } else {
                    0.0
                },
                lobes,
                counter: r.unit() < 0.35,
                rotation: 0.0,
            })
        }
        "spirograph" => {
            let hypo = r.unit() < 0.6;
            let p = int(&mut r, 5, 17);
            let q = if hypo {
                int(&mut r, 2, p - 1)
            } else {
                int(&mut r, 2, 9)
            };
            let copies = int(&mut r, 1, 24);
            let radius = round2(0.97 * f.outer);
            Generator::Spirograph(Spirograph {
                kind: if hypo { Trochoid::Hypo } else { Trochoid::Epi },
                p,
                q,
                pen: round2(r.range(0.3, 1.0)),
                radius,
                copies,
                shrink: round2(r.range(0.0, 0.7) * (radius - f.r_in) / copies as f64),
                turn: deg(&mut r, 0.0, 15.0),
                rotation: 0.0,
            })
        }
        _ => {
            let diamond = r.unit() < 0.5;
            Generator::Hobnail(Hobnail {
                cell: if diamond {
                    HobnailCell::Diamond
                } else {
                    HobnailCell::Square
                },
                spacing: s(&mut r, 1.2, 3.0),
                angle: deg(&mut r, 40.0, 80.0),
                rotation: deg(&mut r, 0.0, 90.0),
            })
        }
    }
}

/// Centre du masque d'un calque (centre du cadran, ou milieu de la boîte
/// du masque sur la plaque) : là où se place le centre d'un générateur
/// qui n'en a pas.
pub fn mask_center(layer: &EngraveLayer, plate: &Plate) -> Vec2 {
    let base = region::mask(&layer.mask, plate);
    GenFrame::of(&base, &layer.mask, None)
        .map(|f| f.center)
        .unwrap_or_else(|| plate.extent() * 0.5)
}

// ---------------------------------------------------------------------------
// Portrait guilloché (R-035)

/// Contraste de l'image d'un portrait guilloché : les gris moyens
/// s'écartent vers le blanc (traits droits) et le noir (amplitude pleine),
/// pour un rendu lisible à l'échelle des traits.
pub const PORTRAIT_CONTRAST: f64 = 1.5;

/// Image d'un portrait : l'image `image` du projet, ou la première image.
pub fn portrait_image(project: &Project, image: Option<u32>) -> Option<u32> {
    project
        .controllers
        .iter()
        .filter(|c| matches!(c.geometry, Geometry::Image { .. }))
        .find(|c| image.is_none_or(|id| c.id == id))
        .map(|c| c.id)
}

/// Préréglage « Portrait guilloché » : le calque `layer` reçoit des vagues
/// serrées d'amplitude de base nulle (le blanc de l'image donne des traits
/// droits) qui suivent le canal Taille ; l'image `image` y agit avec une
/// cible d'amplitude à 0,42 écart (sous la borne des traits voisins : rien
/// n'est borné) et un contraste de [`PORTRAIT_CONTRAST`]. Écart : un
/// centième du plus petit côté de l'image, entre 0,3 et 1,5 mm ; longueur
/// d'onde : 2,5 écarts. Les niveaux, le gamma, le seuil et l'inversion déjà
/// réglés sur l'image sont gardés ; le mode Contours est retiré.
///
/// L'image reste un contrôleur commun : là où elle recouvre des
/// perforations, son canal Taille agit aussi sur elles.
pub fn portrait(project: &mut Project, layer: u32, image: u32) -> Result<(), &'static str> {
    let li = project
        .engraving
        .layers
        .iter()
        .position(|l| l.id == layer)
        .ok_or("engraving.unknown_layer")?;
    let ctrl = project
        .controllers
        .iter_mut()
        .find(|c| c.id == image && matches!(c.geometry, Geometry::Image { .. }))
        .ok_or("engraving.portrait_without_image")?;
    let Geometry::Image { width, height, .. } = ctrl.geometry else {
        unreachable!()
    };
    let spacing = round2((width.min(height) / 100.0).clamp(0.3, 1.5));
    let target = round2(0.42 * spacing);
    let mut inf = ctrl
        .size
        .clone()
        .unwrap_or_else(|| Influence::new(1.0, target));
    inf.target = target;
    inf.contrast = PORTRAIT_CONTRAST;
    inf.edges = None;
    inf.symmetric = false;
    inf.step = 0.0;
    inf.cull = None;
    ctrl.size = Some(inf);
    let l = &mut project.engraving.layers[li];
    l.generator = Generator::Waves(Waves {
        spacing,
        amplitude: 0.0,
        wavelength: round2(2.5 * spacing),
        phase: 0.0,
        angle: 0.0,
        distortion: None,
    });
    l.follow = Follow {
        size: true,
        ..Follow::default()
    };
    Ok(())
}
