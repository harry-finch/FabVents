//! `fabvents` : le moteur FabVents en ligne de commande, et serveur MCP.
//!
//! ```text
//! fabvents info <projet.json>                         mesures et messages (JSON)
//! fabvents export <projet.json> <sortie>…             export selon l'extension :
//!                                                     .svg .dxf .step .zip .png .json
//!                                                     (--engraving : gravure seule,
//!                                                     .svg ou .dxf)
//! fabvents solve <projet.json> --target 40 [--param size|spacing] [-o réglé.json]
//! fabvents template --list                           gabarits et motifs de la galerie
//! fabvents template <40|60|80|92|120|140>             gabarit de grille de ventilateur
//! fabvents template <motif> [--on <projet.json>]      motif de la galerie (sur la plaque
//!                                                     du projet donné, ou 200 × 150 mm)
//! fabvents engrave --list                             préréglages de gravure
//! fabvents engrave <projet.json> --preset <id> | --random <graine> | --generator <nom>
//!                  | --portrait [<image>] [--layer <id>]
//!                                                     générateur guilloché sur un calque
//! fabvents engrave <projet.json> --path --preset <id> | --random <graine> | --generator <nom>
//!                                                     source guillochée du Chemin
//! fabvents convert-paths <projet.json>                Chemin guilloché → tracés dessinés
//! fabvents example                                    projet d'exemple
//! fabvents mcp                                        serveur MCP sur stdio
//! ```

mod mcp;
mod render;
mod tools;

use std::process::ExitCode;

const USAGE: &str = "Usage :
  fabvents info <projet.json>
  fabvents export <projet.json> <sortie.svg|.dxf|.step|.zip|.png|.json>… [--width px] [--engraving]
  fabvents solve <projet.json> --target <%> [--param size|spacing] [-o <réglé.json>]
  fabvents template --list
  fabvents template <40|60|80|92|120|140>
  fabvents template <motif> [--on <projet.json>]
  fabvents engrave --list
  fabvents engrave <projet.json> --preset <id> | --random <graine> | --generator <nom> | --portrait [<image>] [--layer <id> | --path]
  fabvents convert-paths <projet.json>
  fabvents example
  fabvents mcp";

fn read(path: &str) -> Result<fabvents_core::Project, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path} : {e}"))?;
    tools::read_project(&text).map_err(|e| format!("{path} : {e}"))
}

/// Valeur d'une option `--nom valeur`.
fn option<'a>(args: &'a [String], names: &[&str]) -> Option<&'a str> {
    args.windows(2)
        .find(|w| names.contains(&w[0].as_str()))
        .map(|w| w[1].as_str())
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("mcp") => mcp::serve().map_err(|e| e.to_string()),
        Some("example") => {
            println!("{}", fabvents_core::Project::example().to_json_pretty());
            Ok(())
        }
        Some("template") => {
            let id = args.get(1).ok_or(USAGE)?;
            if id == "--list" || id == "-l" {
                print!("{}", tools::template_list());
                return Ok(());
            }
            let p = if let Ok(size) = id.parse::<u32>() {
                fabvents_core::templates::fan_grill(size)
                    .ok_or("taille de ventilateur inconnue (40, 60, 80, 92, 120 ou 140)")?
            } else {
                let m = fabvents_core::gallery::find(id)
                    .ok_or_else(|| format!("motif inconnu « {id} » (fabvents template --list)"))?;
                match option(args, &["--on"]) {
                    Some(path) => m.apply(&read(path)?),
                    None => m.project(),
                }
            };
            println!("{}", p.to_json_pretty());
            Ok(())
        }
        Some("engrave") => {
            let first = args.get(1).ok_or(USAGE)?;
            if first == "--list" || first == "-l" {
                print!("{}", tools::engrave_list());
                return Ok(());
            }
            let p = read(first)?;
            let layer = match option(args, &["--layer"]) {
                Some(s) => Some(s.parse::<u32>().map_err(|_| USAGE)?),
                None => None,
            };
            let src = if let Some(id) = option(args, &["--preset"]) {
                tools::EngraveSource::Preset(id)
            } else if let Some(s) = option(args, &["--random"]) {
                tools::EngraveSource::Random(s.parse().map_err(|_| USAGE)?)
            } else if let Some(kind) = option(args, &["--generator"]) {
                tools::EngraveSource::Generator(kind)
            } else if let Some(i) = args.iter().position(|a| a == "--portrait") {
                let image = match args.get(i + 1).filter(|a| !a.starts_with("--")) {
                    Some(s) => Some(s.parse::<u32>().map_err(|_| USAGE)?),
                    None => None,
                };
                tools::EngraveSource::Portrait(image)
            } else {
                return Err(USAGE.into());
            };
            let q = if args.iter().any(|a| a == "--path") {
                tools::engrave_apply_path(&p, src)?
            } else {
                tools::engrave_apply(&p, layer, src)?
            };
            println!("{}", q.to_json_pretty());
            Ok(())
        }
        Some("convert-paths") => {
            let p = read(args.get(1).ok_or(USAGE)?)?;
            println!("{}", tools::convert_paths(&p)?.to_json_pretty());
            Ok(())
        }
        Some("info") => {
            let p = read(args.get(1).ok_or(USAGE)?)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&tools::report(&p)).unwrap_or_default()
            );
            Ok(())
        }
        Some("export") => {
            let p = read(args.get(1).ok_or(USAGE)?)?;
            let width: u32 = option(args, &["--width"])
                .and_then(|s| s.parse().ok())
                .unwrap_or(2000);
            let only_engraving = args.iter().any(|a| a == "--engraving");
            let outs: Vec<&String> = args[2..]
                .iter()
                .filter(|a| a.contains('.') && !a.starts_with("--"))
                .collect();
            if outs.is_empty() {
                return Err(USAGE.into());
            }
            for out in outs {
                let lower = out.to_lowercase();
                let format = if lower.ends_with(".svg") {
                    "svg"
                } else if lower.ends_with(".dxf") {
                    "dxf"
                } else if lower.ends_with(".step") || lower.ends_with(".stp") {
                    "step"
                } else if lower.ends_with(".zip") {
                    "step_zip"
                } else if lower.ends_with(".png") {
                    "png"
                } else if lower.ends_with(".json") {
                    "project"
                } else {
                    return Err(format!("{out} : extension inconnue"));
                };
                let format = match (only_engraving, format) {
                    (false, f) => f,
                    (true, "svg") => "engrave_svg",
                    (true, "dxf") => "engrave_dxf",
                    (true, _) => {
                        return Err(format!(
                            "{out} : la gravure seule s'exporte en .svg ou .dxf"
                        ))
                    }
                };
                let (bytes, _) = tools::export_bytes(&p, format, width)?;
                std::fs::write(out, &bytes).map_err(|e| format!("{out} : {e}"))?;
                eprintln!("{out} ({} octets)", bytes.len());
            }
            Ok(())
        }
        Some("solve") => {
            let p = read(args.get(1).ok_or(USAGE)?)?;
            let target: f64 = option(args, &["--target", "-t"])
                .and_then(|s| s.parse().ok())
                .ok_or(USAGE)?;
            let param = tools::parse_param(option(args, &["--param", "-p"]).unwrap_or("size"))?;
            let (q, s) = tools::solve(&p, target, param)?;
            eprintln!("{}", serde_json::to_string_pretty(&s).unwrap_or_default());
            let json = q.to_json_pretty();
            match option(args, &["-o", "--output"]) {
                Some(out) => std::fs::write(out, json).map_err(|e| format!("{out} : {e}"))?,
                None => println!("{json}"),
            }
            Ok(())
        }
        Some("--version" | "-V") => {
            println!("fabvents {}", fabvents_core::ENGINE_VERSION);
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
