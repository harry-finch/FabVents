//! Serveur MCP (Model Context Protocol) sur stdio : JSON-RPC 2.0, un message
//! par ligne. Rien d'autre que les réponses n'est écrit sur la sortie
//! standard (les journaux vont sur la sortie d'erreur).
//!
//! Outils : guide du format, galerie de motifs, nouveau projet (exemple,
//! gabarit ou motif de la galerie), préréglages de gravure (d'un calque ou
//! de la source guillochée d'un Chemin), conversion en tracés, calcul
//! (mesures et messages), solveur de taux d'ouverture, aperçu PNG, export
//! dans un fichier.

use crate::render::base64;
use crate::tools;
use fabvents_core::{gallery, templates, Project};
use serde_json::{json, Value};
use std::io::{BufRead, Write};

const PROTOCOL: &str = "2025-06-18";

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": { "type": "object", "properties": properties, "required": required },
    })
}

fn project_prop() -> Value {
    json!({ "type": "object", "description": "Projet FabVents (format JSON `fabvents.project`, voir fabvents_guide)." })
}

pub fn tools_list() -> Value {
    json!([
        tool("fabvents_guide", "Guide du format de projet FabVents (dispositions, formes, contrôleurs, unités). À lire avant de modifier un projet.", json!({}), &[]),
        tool("fabvents_gallery", "Motifs de la galerie intégrée : identifiant, titre et description de chacun (nid d'abeille, persiennes, grille d'enceinte, Fibonacci, labyrinthe, Truchet…). À appliquer avec fabvents_new_project (`kind: gallery`).", json!({}), &[]),
        tool(
            "fabvents_new_project",
            "Nouveau projet de départ : `example` (plaque 200 × 150 avec contrôleurs), `default` (grille simple), `fan` (grille de ventilateur, avec `fan_size` 40, 60, 80, 92, 120 ou 140) ou `gallery` (motif `motif` de la galerie, voir fabvents_gallery ; sur la plaque de `project` s'il est donné — contour, dimensions, marge, zone, épaisseur, éléments de plaque et fabrication gardés, motif adapté à la zone utile — sinon sur une plaque 200 × 150 mm).",
            json!({ "kind": { "type": "string", "enum": ["example", "default", "fan", "gallery"] }, "fan_size": { "type": "integer" }, "motif": { "type": "string", "description": "Identifiant d'un motif de la galerie (kind gallery)." }, "project": project_prop() }),
            &["kind"],
        ),
        tool(
            "fabvents_engraving",
            "Gravure guillochée : sans `project`, la liste des préréglages (identifiant, titre, description) et des générateurs. Avec `project` et l'un de `preset` (identifiant d'un préréglage), `seed` (tirage au hasard reproductible : même graine, même calque → mêmes réglages) `generator` (générateur à ses réglages de départ) ou `portrait` (portrait guilloché : identifiant d'un contrôleur image, ou `true` pour la première image ; vagues serrées dont l'amplitude suit l'image, calque qui suit le canal Taille), renvoie le projet dont le calque `layer` (le premier à défaut ; un calque sur la zone utile est créé s'il n'y en a aucun) reçoit ce générateur, adapté à son masque (rayons, écarts).",
            json!({ "project": project_prop(), "preset": { "type": "string" }, "seed": { "type": "integer", "minimum": 0 }, "generator": { "type": "string", "enum": fabvents_core::project::GENERATORS }, "portrait": { "type": ["integer", "boolean"], "description": "Portrait guilloché : identifiant du contrôleur image, ou true (première image)." }, "layer": { "type": "integer", "description": "Identifiant du calque (`engraving.layers[].id`)." }, "path": { "type": "boolean", "description": "Vrai : le générateur devient la source guillochée de la disposition Chemin (R-036), écarts à l'échelle de l'espacement des perforations, au lieu d'un calque." } }),
            &[],
        ),
        tool(
            "fabvents_convert_paths",
            "« Convertir en tracés » : la disposition Chemin dont la source est un générateur guilloché (`layout.source`) prend ses courbes pour tracés dessinés (`layout.paths`, modifiables nœud par nœud) ; la géométrie des perforations est identique. Renvoie le projet converti.",
            json!({ "project": project_prop() }),
            &["project"],
        ),
        tool(
            "fabvents_compute",
            "Calcule un projet : nombre de perforations, taux d'ouverture (%), nervure minimale (mm), statistiques, mesures de la gravure (traits, longueurs, temps estimé) et messages du moteur (codes stables).",
            json!({ "project": project_prop() }),
            &["project"],
        ),
        tool(
            "fabvents_solve_open_ratio",
            "Règle la taille de base (`size`) ou l'espacement (`spacing`) pour atteindre un taux d'ouverture visé (%), sans nervure plus fine que `fabrication.min_bridge`. Renvoie le projet réglé et le bilan (`reached` faux si le taux est hors d'atteinte : meilleur réglage possible).",
            json!({ "project": project_prop(), "target": { "type": "number", "description": "Taux d'ouverture visé, en %." }, "param": { "type": "string", "enum": ["size", "spacing"] } }),
            &["project", "target"],
        ),
        tool(
            "fabvents_preview",
            "Aperçu PNG du motif (plaque grise, perforations transparentes, traits gravés en clair).",
            json!({ "project": project_prop(), "width": { "type": "integer", "description": "Largeur en pixels (16 à 4096, 800 par défaut)." } }),
            &["project"],
        ),
        tool(
            "fabvents_export",
            "Exporte le projet dans un fichier : `svg` (laser), `dxf` (R12, mm), `engrave_svg` ou `engrave_dxf` (gravure seule, traceur), `step` (solide B-Rep), `step_zip` (une dalle par fichier), `png` ou `project` (JSON). La gravure (`engraving`) est écrite avant les découpes dans le SVG et le DXF. `path` : chemin absolu du fichier à écrire.",
            json!({ "project": project_prop(), "format": { "type": "string", "enum": tools::FORMATS }, "path": { "type": "string" } }),
            &["project", "format", "path"],
        ),
    ])
}

fn text(s: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": s.into() }] })
}

fn failure(s: impl Into<String>) -> Value {
    json!({ "content": [{ "type": "text", "text": s.into() }], "isError": true })
}

fn project_arg(args: &Value) -> Result<Project, String> {
    let p = args.get("project").ok_or("argument `project` manquant")?;
    let text = if let Some(s) = p.as_str() {
        s.to_string()
    } else {
        p.to_string()
    };
    tools::read_project(&text)
}

/// Exécute un outil ; l'erreur métier revient comme résultat `isError`.
pub fn call(name: &str, args: &Value) -> Value {
    let run = || -> Result<Value, String> {
        match name {
            "fabvents_guide" => Ok(text(tools::GUIDE)),
            "fabvents_gallery" => Ok(text(
                serde_json::to_string_pretty(&tools::gallery_json()).unwrap_or_default(),
            )),
            "fabvents_new_project" => {
                let p = match args
                    .get("kind")
                    .and_then(Value::as_str)
                    .unwrap_or("example")
                {
                    "default" => Project::default(),
                    "fan" => {
                        let size =
                            args.get("fan_size").and_then(Value::as_u64).unwrap_or(120) as u32;
                        templates::fan_grill(size)
                            .ok_or("taille de ventilateur inconnue (40, 60, 80, 92, 120 ou 140)")?
                    }
                    "gallery" => {
                        let id = args
                            .get("motif")
                            .and_then(Value::as_str)
                            .ok_or("argument `motif` manquant (voir fabvents_gallery)")?;
                        let m = gallery::find(id).ok_or_else(|| {
                            format!("motif inconnu « {id} » (voir fabvents_gallery)")
                        })?;
                        if args.get("project").is_some() {
                            m.apply(&project_arg(args)?)
                        } else {
                            m.project()
                        }
                    }
                    _ => Project::example(),
                };
                Ok(text(p.to_json_pretty()))
            }
            "fabvents_engraving" => {
                if args.get("project").is_none() {
                    return Ok(text(
                        serde_json::to_string_pretty(&tools::engrave_presets_json())
                            .unwrap_or_default(),
                    ));
                }
                let p = project_arg(args)?;
                let layer = args.get("layer").and_then(Value::as_u64).map(|v| v as u32);
                let src = if let Some(id) = args.get("preset").and_then(Value::as_str) {
                    tools::EngraveSource::Preset(id)
                } else if let Some(seed) = args.get("seed").and_then(Value::as_u64) {
                    tools::EngraveSource::Random(seed)
                } else if let Some(kind) = args.get("generator").and_then(Value::as_str) {
                    tools::EngraveSource::Generator(kind)
                } else if let Some(v) = args.get("portrait") {
                    tools::EngraveSource::Portrait(v.as_u64().map(|i| i as u32))
                } else {
                    return Err("donnez `preset`, `seed`, `generator` ou `portrait`".into());
                };
                if args.get("path").and_then(Value::as_bool) == Some(true) {
                    return Ok(text(tools::engrave_apply_path(&p, src)?.to_json_pretty()));
                }
                Ok(text(tools::engrave_apply(&p, layer, src)?.to_json_pretty()))
            }
            "fabvents_convert_paths" => {
                let p = project_arg(args)?;
                Ok(text(tools::convert_paths(&p)?.to_json_pretty()))
            }
            "fabvents_compute" => {
                let p = project_arg(args)?;
                Ok(text(
                    serde_json::to_string_pretty(&tools::report(&p)).unwrap_or_default(),
                ))
            }
            "fabvents_solve_open_ratio" => {
                let p = project_arg(args)?;
                let target = args
                    .get("target")
                    .and_then(Value::as_f64)
                    .ok_or("argument `target` manquant")?;
                let param = tools::parse_param(
                    args.get("param").and_then(Value::as_str).unwrap_or("size"),
                )?;
                let (q, s) = tools::solve(&p, target, param)?;
                Ok(text(format!(
                    "{}\n\nProjet réglé :\n{}",
                    serde_json::to_string_pretty(&s).unwrap_or_default(),
                    q.to_json_pretty()
                )))
            }
            "fabvents_preview" => {
                let p = project_arg(args)?;
                let width = args.get("width").and_then(Value::as_u64).unwrap_or(800) as u32;
                let (png, _) = tools::export_bytes(&p, "png", width)?;
                Ok(
                    json!({ "content": [{ "type": "image", "data": base64(&png), "mimeType": "image/png" }] }),
                )
            }
            "fabvents_export" => {
                let p = project_arg(args)?;
                let format = args
                    .get("format")
                    .and_then(Value::as_str)
                    .ok_or("argument `format` manquant")?;
                let path = args
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or("argument `path` manquant")?;
                if !std::path::Path::new(path).is_absolute() {
                    return Err("`path` doit être un chemin absolu".into());
                }
                let (bytes, _) = tools::export_bytes(&p, format, 2000)?;
                std::fs::write(path, &bytes).map_err(|e| format!("écriture impossible : {e}"))?;
                Ok(text(format!("{path} écrit ({} octets).", bytes.len())))
            }
            other => Err(format!("outil inconnu : {other}")),
        }
    };
    run().unwrap_or_else(failure)
}

/// Réponse à un message JSON-RPC (`None` pour une notification).
pub fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id")?.clone();
    let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "fabvents", "version": fabvents_core::ENGINE_VERSION },
            "instructions": "Générateur de motifs de perforation (grilles de ventilation, de haut-parleur, panneaux). Lisez fabvents_guide, partez de fabvents_new_project, vérifiez avec fabvents_compute et fabvents_preview, puis exportez.",
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools_list() })),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            Ok(call(name, &args))
        }
        _ => Err(json!({ "code": -32601, "message": format!("méthode inconnue : {method}") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

/// Boucle stdio : une requête par ligne, une réponse par ligne.
pub fn serve() -> std::io::Result<()> {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&msg),
            Err(e) => {
                eprintln!("[fabvents mcp] message illisible : {e}");
                Some(
                    json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "JSON illisible" } }),
                )
            }
        };
        if let Some(r) = reply {
            writeln!(out, "{r}")?;
            out.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rpc(method: &str, params: Value) -> Value {
        handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })).unwrap()
    }

    #[test]
    fn handshake_and_tools() {
        let r = rpc("initialize", json!({ "protocolVersion": "2025-06-18" }));
        assert_eq!(r["result"]["serverInfo"]["name"], "fabvents");
        let tools = rpc("tools/list", json!({}));
        assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 9);
        assert!(
            handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none()
        );
    }

    #[test]
    fn generate_solve_preview() {
        let r = rpc(
            "tools/call",
            json!({ "name": "fabvents_new_project", "arguments": { "kind": "fan", "fan_size": 80 } }),
        );
        let project: Value =
            serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        let c = rpc(
            "tools/call",
            json!({ "name": "fabvents_compute", "arguments": { "project": project } }),
        );
        assert!(c["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("open_ratio"));
        let s = rpc(
            "tools/call",
            json!({ "name": "fabvents_solve_open_ratio", "arguments": { "project": project, "target": 30, "param": "size" } }),
        );
        assert!(s["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("\"reached\""));
        let p = rpc(
            "tools/call",
            json!({ "name": "fabvents_preview", "arguments": { "project": project, "width": 200 } }),
        );
        assert_eq!(p["result"]["content"][0]["mimeType"], "image/png");
        let bad = rpc(
            "tools/call",
            json!({ "name": "fabvents_export", "arguments": { "project": project, "format": "svg", "path": "relatif.svg" } }),
        );
        assert_eq!(bad["result"]["isError"], true);
    }

    #[test]
    fn engraving_presets_are_listed_and_applied() {
        let r = call("fabvents_engraving", &json!({}));
        let list: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(
            list["presets"].as_array().unwrap().len(),
            fabvents_core::engrave::presets::PRESETS.len()
        );
        let p = serde_json::to_value(Project::example()).unwrap();
        let r = call(
            "fabvents_engraving",
            &json!({ "project": p, "preset": "spirograph_10_3" }),
        );
        let q = Project::from_json(r["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(q.engraving.layers[0].generator.kind(), "spirograph");
        let r = call("fabvents_engraving", &json!({ "project": p }));
        assert_eq!(r["isError"], true);
        // Portrait sans image : refusé.
        let r = call(
            "fabvents_engraving",
            &json!({ "project": p, "portrait": true }),
        );
        assert_eq!(r["isError"], true);
    }

    #[test]
    fn path_source_and_conversion_are_exposed() {
        let mut p = Project::example();
        p.layout = fabvents_core::project::Layout::Path(fabvents_core::project::PathLayout {
            spacing: 6.0,
            ..Default::default()
        });
        let r = call(
            "fabvents_engraving",
            &json!({ "project": serde_json::to_value(&p).unwrap(), "generator": "rosette", "path": true }),
        );
        let q = Project::from_json(r["content"][0]["text"].as_str().unwrap()).unwrap();
        let fabvents_core::project::Layout::Path(l) = &q.layout else {
            panic!()
        };
        assert!(matches!(
            l.source,
            fabvents_core::project::PathSource::Guilloche(_)
        ));
        assert!(q.engraving.layers.is_empty());
        let r = call(
            "fabvents_convert_paths",
            &json!({ "project": serde_json::to_value(&q).unwrap() }),
        );
        let c = Project::from_json(r["content"][0]["text"].as_str().unwrap()).unwrap();
        let fabvents_core::project::Layout::Path(l) = &c.layout else {
            panic!()
        };
        assert!(!l.paths.is_empty() && l.source == Default::default());
        let r = call(
            "fabvents_convert_paths",
            &json!({ "project": serde_json::to_value(&c).unwrap() }),
        );
        assert_eq!(r["isError"], true);
    }

    #[test]
    fn gallery_lists_and_applies_motifs() {
        let r = rpc(
            "tools/call",
            json!({ "name": "fabvents_gallery", "arguments": {} }),
        );
        let list: Value =
            serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(list.as_array().unwrap().len(), gallery::MOTIFS.len());
        assert_eq!(list[0]["id"], "honeycomb");
        let fan = templates::fan_grill(120).unwrap();
        let r = rpc(
            "tools/call",
            json!({ "name": "fabvents_new_project", "arguments": { "kind": "gallery", "motif": "louvers", "project": serde_json::to_value(&fan).unwrap() } }),
        );
        let p = Project::from_json(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(p.plate, fan.plate);
        assert_eq!(p.features, fan.features);
        assert_ne!(p.layout, fan.layout);
        let r = rpc(
            "tools/call",
            json!({ "name": "fabvents_new_project", "arguments": { "kind": "gallery", "motif": "swirl" } }),
        );
        let p = Project::from_json(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(p.plate, fabvents_core::project::Plate::default());
        let bad = rpc(
            "tools/call",
            json!({ "name": "fabvents_new_project", "arguments": { "kind": "gallery", "motif": "rien" } }),
        );
        assert_eq!(bad["result"]["isError"], true);
    }
}
