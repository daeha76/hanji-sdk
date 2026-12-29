//! hantarae-gen — 서식 채우기 명령줄 도구
//!
//!   hantarae-gen fields <서식.hwp|hwpx>
//!   hantarae-gen tables <서식.hwp|hwpx>
//!   hantarae-gen fill <서식> <데이터.json> -o <출력.hwpx|hwp|pdf> [--font-dir <폴더>]...
//!   hantarae-gen name-cells <서식> <셀지도.json> -o <서식-준비.hwpx|hwp>   빈 칸에 셀 이름 붙이기
//!   hantarae-gen fonts <서식> [--font-dir <폴더>]...

use hantarae_sdk_core::{OutputFormat, PdfFontReport, PdfOptions, Template};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "사용법:
  hantarae-gen fields <서식.hwp|hwpx>
  hantarae-gen tables <서식.hwp|hwpx>
  hantarae-gen fill <서식> <데이터.json> -o <출력.hwpx|hwp|pdf> [--font-dir <폴더>]...
  hantarae-gen name-cells <서식> <셀지도.json> -o <서식-준비.hwpx|hwp>   빈 칸에 셀 이름 붙이기
  hantarae-gen fonts <서식> [--font-dir <폴더>]...   PDF 글꼴 대체 보고서(JSON)";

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
            println!("hantarae-gen {}", hantarae_sdk_core::version());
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
        Some("name-cells") if args.len() == 5 && args[3] == "-o" => {
            let mut t = open(&args[1])?;
            let map = std::fs::read_to_string(&args[2]).map_err(|e| format!("{}: {e}", args[2]))?;
            let n = t.name_cells_json(&map).map_err(|e| e.to_string())?;
            let out = Path::new(&args[4]);
            let fmt = out
                .extension()
                .and_then(|e| e.to_str())
                .and_then(OutputFormat::from_name)
                .filter(|f| *f != OutputFormat::Pdf)
                .ok_or("서식 준비 결과는 .hwpx·.hwp 로만 저장해요")?;
            let bytes = t.save(fmt).map_err(|e| e.to_string())?;
            std::fs::write(out, bytes).map_err(|e| format!("{}: {e}", out.display()))?;
            eprintln!("{} 저장 · 셀 이름 {n}개 붙임", out.display());
            Ok(())
        }
        Some("fonts") if args.len() >= 2 => {
            let t = open(&args[1])?;
            let opts = pdf_options(&args[2..])?;
            let report = t.pdf_font_report(&opts).map_err(|e| e.to_string())?;
            let json = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
            println!("{json}");
            print_font_warnings(&report);
            Ok(())
        }
        Some("fill") if args.len() >= 5 && args[3] == "-o" => {
            let pdf_opts = pdf_options(&args[5..])?;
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
            let bytes = if fmt == OutputFormat::Pdf {
                let (bytes, fonts) = t
                    .save_pdf_with_report(&pdf_opts)
                    .map_err(|e| e.to_string())?;
                print_font_warnings(&fonts);
                bytes
            } else {
                t.save(fmt).map_err(|e| e.to_string())?
            };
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

/// `--font-dir <폴더>` 반복만 받는다.
fn pdf_options(rest: &[String]) -> Result<PdfOptions, String> {
    let mut opts = PdfOptions::default();
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        match (flag.as_str(), it.next()) {
            ("--font-dir", Some(dir)) => opts.font_dirs.push(dir.clone()),
            _ => return Err(USAGE.into()),
        }
    }
    Ok(opts)
}

fn print_font_warnings(r: &PdfFontReport) {
    for f in r.fonts.iter().filter(|f| !f.found) {
        let used: Vec<&str> = f.used.iter().map(|u| u.family.as_str()).collect();
        eprintln!(
            "  글꼴 대체: {} → {} ({}자, {:?}쪽)",
            f.requested,
            used.join(", "),
            f.glyphs,
            f.pages
        );
    }
    if r.missing_glyphs > 0 {
        eprintln!(
            "  빈 네모로 찍힌 글자 {}개: {}",
            r.missing_glyphs, r.missing_chars
        );
    }
}

fn open(path: &str) -> Result<Template, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Template::open(&bytes).map_err(|e| e.to_string())
}
