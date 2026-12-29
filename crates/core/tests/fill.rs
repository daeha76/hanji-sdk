use hantarae_sdk_core::{Error, OutputFormat, PdfOptions, Template};

fn fixture(name: &str) -> Vec<u8> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
    std::fs::read(format!("{path}{name}")).unwrap()
}

#[test]
fn 누름틀_목록() {
    let t = Template::open(&fixture("field-01.hwp")).unwrap();
    let fields = t.fields();
    assert!(!fields.is_empty(), "field-01.hwp 에는 누름틀이 있어야 함");
    eprintln!(
        "{:#?}",
        fields
            .iter()
            .map(|f| (&f.name, f.occurrence, f.cell))
            .collect::<Vec<_>>()
    );
}

#[test]
fn 채우고_저장하면_값이_남는다() {
    let mut t = Template::open(&fixture("field-01.hwp")).unwrap();
    let name = t.fields()[0].name.clone();
    let data = serde_json::json!({ name.clone(): "오픈HWP 테스트", "없는키": 1 }).to_string();
    let report = t.fill_json(&data).unwrap();
    assert!(report.filled > 0);
    assert_eq!(report.unknown_keys, vec!["없는키".to_string()]);

    for fmt in [OutputFormat::Hwpx, OutputFormat::Hwp] {
        let bytes = t.save(fmt).unwrap();
        let again = Template::open(&bytes).unwrap();
        assert!(
            again
                .fields()
                .iter()
                .any(|f| f.name == name && f.value == "오픈HWP 테스트"),
            "{fmt:?} 저장본에 값이 없음"
        );
    }
}

#[test]
fn pdf_저장() {
    let t = Template::open(&fixture("field-01.hwp")).unwrap();
    let pdf = t.save(OutputFormat::Pdf).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
}

#[test]
fn hwpx_서식도_열린다() {
    for name in ["Table.hwpx", "sample1.hwpx"] {
        let t = Template::open(&fixture(name)).unwrap();
        assert!(t.page_count() > 0);
        t.save(OutputFormat::Hwpx).unwrap();
    }
}

#[test]
fn 잘못된_데이터() {
    let mut t = Template::open(&fixture("field-01.hwp")).unwrap();
    assert!(matches!(t.fill_json("[1,2]"), Err(Error::Data(_))));
    assert!(matches!(Template::open(b"not hwp"), Err(Error::Open(_))));
}

/// 글꼴 폴더를 지정하면 그 글꼴이 PDF에 들어간다.
/// HANTARAE_TEST_FONT_DIR(Noto Sans CJK KR이 든 폴더)가 없으면 건너뛴다.
#[test]
fn pdf_글꼴_폴더_지정() {
    let Ok(dir) = std::env::var("HANTARAE_TEST_FONT_DIR") else {
        eprintln!("HANTARAE_TEST_FONT_DIR 없음 — 건너뜀");
        return;
    };
    let mut t = Template::open(&fixture("field-01.hwp")).unwrap();
    t.fill_json(r#"{"회사명":"동일 주식회사"}"#).unwrap();
    let opts = PdfOptions {
        font_dirs: vec![dir],
        ..PdfOptions::default()
    };
    let pdf = t.save_pdf(&opts).unwrap();
    let has = |needle: &[u8]| pdf.windows(needle.len()).any(|w| w == needle);
    assert!(
        has(b"NotoSansCJK"),
        "PDF에 지정 폴더의 글꼴이 임베드되지 않음"
    );
}

#[test]
fn pdf_옵션_json() {
    let o: PdfOptions = serde_json::from_str(r#"{"font_dirs":["/opt/fonts"]}"#).unwrap();
    assert!(o.embed_text);
    assert_eq!(o.font_dirs, vec!["/opt/fonts".to_string()]);
}

#[test]
fn pdf_글꼴_보고서() {
    let t = Template::open(&fixture("sample1.hwpx")).unwrap();
    let mut opts = PdfOptions::default();
    if let Ok(dir) = std::env::var("HANTARAE_TEST_FONT_DIR") {
        opts.font_dirs.push(dir);
    }
    let (pdf, report) = t.save_pdf_with_report(&opts).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    eprintln!("{}", serde_json::to_string_pretty(&report).unwrap());
    assert!(
        !report.fonts.is_empty(),
        "글자가 있는 문서면 글꼴이 하나 이상 나와야 함"
    );
    for f in &report.fonts {
        assert!(f.glyphs > 0);
        assert_eq!(f.used.iter().map(|u| u.glyphs).sum::<usize>(), f.glyphs);
        assert!(!f.pages.is_empty());
        assert_eq!(report.missing_fonts.contains(&f.requested), !f.found);
        if !f.found {
            assert_eq!(
                f.substituted_glyphs, f.glyphs,
                "없는 글꼴은 전부 대체돼야 함"
            );
        }
    }
}

#[test]
fn pdf_숫자는_이모지_글꼴로_찍히지_않는다() {
    // 한글 글꼴이 없는 서버에서 rhwp 글꼴 사슬이 이모지 글꼴을 기본으로 골라
    // 숫자가 컬러 이모지로 찍히던 문제 (Table.hwpx 에는 숫자가 많다)
    let t = Template::open(&fixture("Table.hwpx")).unwrap();
    let (pdf, report) = t.save_pdf_with_report(&PdfOptions::default()).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    for f in &report.fonts {
        for u in &f.used {
            assert!(
                !u.family.to_ascii_lowercase().contains("emoji"),
                "{} → {} ({}자)",
                f.requested,
                u.family,
                u.glyphs
            );
        }
    }
}
