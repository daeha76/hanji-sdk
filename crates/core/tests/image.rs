//! 이름 붙은 셀에 그림 넣기. Table.hwpx의 머리 셀 이름 "표1", 데이터 셀 "name".
use hantarae_sdk_core::{ImageOptions, OutputFormat, Template};

/// 4×2 픽셀 빨간 PNG
const PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAACCAIAAADwyuo0AAAAEElEQVR4nGP4z8AARwzIHABvqgf5gNwAKAAAAABJRU5ErkJggg==";

fn fixture() -> Template {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/fixtures/Table.hwpx"
    );
    Template::open(&std::fs::read(path).unwrap()).unwrap()
}

fn cell<'a>(
    t: &'a hantarae_sdk_core::TableInfo,
    row: u16,
    col: u16,
) -> &'a hantarae_sdk_core::CellInfo {
    t.cells
        .iter()
        .find(|c| c.row == row && c.col == col)
        .unwrap()
}

#[test]
fn 셀에_그림_넣고_저장() {
    let mut t = fixture();
    let report = t
        .fill_json(&serde_json::json!({ "표1": {"image": PNG_B64, "width_mm": 10} }).to_string())
        .unwrap();
    assert_eq!(report.images["표1"], 1);
    for fmt in [OutputFormat::Hwpx, OutputFormat::Hwp] {
        let again = Template::open(&t.save(fmt).unwrap()).unwrap();
        let info = &again.tables()[0];
        let c = cell(info, 0, 0);
        assert_eq!(c.pictures, 1, "{fmt:?}");
        assert_eq!(c.text, "", "{fmt:?} 글자는 지워져야 함");
    }
    assert!(t.save(OutputFormat::Pdf).unwrap().starts_with(b"%PDF"));
}

#[test]
fn 글자_유지_옵션과_반복_행_뒤_그림() {
    let mut t = fixture();
    // 반복 행으로 6행이 된 뒤 같은 이름 셀 6개 모두에 그림
    let rows: Vec<_> = (0..6)
        .map(|i| serde_json::json!({"name": format!("학생{i}")}))
        .collect();
    let data = serde_json::json!({ "성적": rows, "name": {"image": PNG_B64, "keep_text": true} });
    let report = t.fill_json(&data.to_string()).unwrap();
    assert_eq!(report.images["name"], 6);
    let info = &t.tables()[0];
    for r in 1..=6 {
        let c = cell(info, r, 0);
        assert_eq!(
            (c.pictures, c.text.as_str()),
            (1, format!("학생{}", r - 1).as_str())
        );
    }
}

#[test]
fn 잘못된_그림() {
    let mut t = fixture();
    assert!(t
        .set_cell_image("표1", 0, b"not image", &ImageOptions::default())
        .is_err());
    assert!(t.fill_json(r#"{"표1": {"image": "!!!"}}"#).is_err());
    let r = t
        .fill_json(&serde_json::json!({ "없는셀": {"image": PNG_B64} }).to_string())
        .unwrap();
    assert_eq!(r.unknown_keys, ["없는셀"]);
}
