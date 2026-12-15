use openhwp_sdk_core::{Error, OutputFormat, Template};

fn fixture(name: &str) -> Vec<u8> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
    std::fs::read(format!("{path}{name}")).unwrap()
}

#[test]
fn 누름틀_목록() {
    let t = Template::open(&fixture("field-01.hwp")).unwrap();
    let fields = t.fields();
    assert!(!fields.is_empty(), "field-01.hwp 에는 누름틀이 있어야 함");
    eprintln!("{:#?}", fields.iter().map(|f| (&f.name, f.occurrence, f.cell)).collect::<Vec<_>>());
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
            again.fields().iter().any(|f| f.name == name && f.value == "오픈HWP 테스트"),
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
