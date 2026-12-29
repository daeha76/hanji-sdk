//! 서식 준비(셀 이름 붙이기)와 글자 자리 바꾸기

use hantarae_sdk_core::{OutputFormat, Template};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/../../tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn cell_text(t: &Template, row: u16, col: u16) -> String {
    t.tables()[0]
        .cells
        .iter()
        .find(|c| c.row == row && c.col == col)
        .unwrap()
        .text
        .clone()
}

#[test]
fn name_cells_then_fill_by_name_survives_hwp_and_hwpx() {
    let mut t = Template::open(&fixture("Table.hwpx")).unwrap();
    // 표를 셀 글자("국어")로 찾고, 이름 없는 머리 칸 두 개에 같은 이름을 붙인다
    let n = t
        .name_cells_json(r#"{ "국어": { "과목": [[0, 1], [0, 2]], "합계": [0, 3] } }"#)
        .unwrap();
    assert_eq!(n, 3);

    for fmt in [OutputFormat::Hwp, OutputFormat::Hwpx] {
        let mut p = Template::open(&t.save(fmt).unwrap()).unwrap();
        let names: Vec<_> = p
            .fields()
            .into_iter()
            .filter(|f| f.cell)
            .map(|f| f.name)
            .collect();
        assert!(names.contains(&"과목".to_string()) && names.contains(&"합계".to_string()));

        let r = p
            .fill_json(r#"{ "과목": ["KOR", "ENG"], "합계": "SUM" }"#)
            .unwrap();
        assert!(r.unknown_keys.is_empty(), "{:?}", r.unknown_keys);
        assert_eq!(cell_text(&p, 0, 1), "KOR");
        assert_eq!(cell_text(&p, 0, 2), "ENG");
        assert_eq!(cell_text(&p, 0, 3), "SUM");
    }
}

#[test]
fn name_cells_rejects_unknown_table_or_cell() {
    let mut t = Template::open(&fixture("Table.hwpx")).unwrap();
    assert!(t
        .name_cells_json(r#"{ "없는 글자": { "a": [0, 0] } }"#)
        .is_err());
    assert!(t
        .name_cells_json(r##"{ "#0": { "a": [99, 0] } }"##)
        .is_err());
    assert!(t.name_cells_json(r##"{ "#0": { "a": [1] } }"##).is_err());
}

#[test]
fn replace_in_table_and_via_fill_json() {
    let mut t = Template::open(&fixture("Table.hwpx")).unwrap();
    assert_eq!(t.replace_text(Some("국어"), "개똥이", "홍길동").unwrap(), 1);
    assert_eq!(cell_text(&t, 1, 0), "홍길동");
    assert_eq!(t.replace_text(Some("#0"), "없는말", "x").unwrap(), 0);

    let r = t
        .fill_json(r#"{ "$replace": [{ "table": "국어", "find": "홍길동", "with": "김철수" }] }"#)
        .unwrap();
    assert_eq!(r.replaced, 1);
    assert!(
        r.unknown_keys.is_empty(),
        "$ 키는 보고서의 오타 목록에 넣지 않는다"
    );
    assert_eq!(cell_text(&t, 1, 0), "김철수");
}
