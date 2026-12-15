//! openhwp-gen — 서식 채우기 명령줄 도구
//!
//!   openhwp-gen fields <서식.hwp|hwpx>
//!   openhwp-gen tables <서식.hwp|hwpx>
//!   openhwp-gen fill <서식> <데이터.json> -o <출력.hwpx|hwp|pdf>

use openhwp_sdk_core::{OutputFormat, Template};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "사용법:
  openhwp-gen fields <서식.hwp|hwpx>
  openhwp-gen tables <서식.hwp|hwpx>
  openhwp-gen fill <서식> <데이터.json> -o <출력.hwpx|hwp|pdf>";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("{msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("--version") => {
            println!("openhwp-gen {}", openhwp_sdk_core::version());
            Ok(())
        }
        Some("fields") if args.len() == 2 => {
            let t = open(&args[1])?;
            let json = serde_json::to_string_pretty(&t.fields()).map_err(|e| e.to_string())?;
            println!("{json}");
            Ok(())
        }
        Some("tables") if args.len() == 2 => {
            let t = open(&args[1])?;
            let json = serde_json::to_string_pretty(&t.tables()).map_err(|e| e.to_string())?;
            println!("{json}");
            Ok(())
        }
        Some("fill") if args.len() == 5 && args[3] == "-o" => {
            let mut t = open(&args[1])?;
            let data =
                std::fs::read_to_string(&args[2]).map_err(|e| format!("{}: {e}", args[2]))?;
            let report = t.fill_json(&data).map_err(|e| e.to_string())?;
            let out = Path::new(&args[4]);
            let fmt = out
                .extension()
                .and_then(|e| e.to_str())
                .and_then(OutputFormat::from_name)
                .ok_or("출력 확장자는 .hwpx·.hwp·.pdf 중 하나예요")?;
            let bytes = t.save(fmt).map_err(|e| e.to_string())?;
            std::fs::write(out, bytes).map_err(|e| format!("{}: {e}", out.display()))?;
            eprintln!(
                "{} 저장 · 채움 {}개 · 서식에 없는 키 {:?} · 안 채운 누름틀 {:?}",
                out.display(),
                report.filled,
                report.unknown_keys,
                report.unfilled_fields
            );
            for (key, r) in &report.tables {
                eprintln!(
                    "  표 {key}: {}행 (서식 {}행, +{} −{})",
                    r.rows, r.template_rows, r.added, r.removed
                );
            }
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn open(path: &str) -> Result<Template, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Template::open(&bytes).map_err(|e| e.to_string())
}
