//! 표 반복 행. Table.hwpx: 6행×4열, 1~4행 셀 이름 name/kor/eng/math, 5행 합계.
use hantarae_sdk_core::{OutputFormat, Template};

fn fixture(name: &str) -> Vec<u8> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/");
    std::fs::read(format!("{path}{name}")).unwrap()
}

fn rows(n: usize) -> serde_json::Value {
    (0..n)
        .map(|i| serde_json::json!({"name": format!("학생{i}"), "kor": 90 + i, "eng": i, "math": "-"}))
        .collect()
}

fn score_table(t: &Template) -> hantarae_sdk_core::TableInfo {
    t.tables()
        .into_iter()
        .find(|t| t.cells.iter().any(|c| c.name.as_deref() == Some("kor")))
        .unwrap()
}

fn row_texts(info: &hantarae_sdk_core::TableInfo, row: u16) -> Vec<String> {
    let mut cells: Vec<_> = info.cells.iter().filter(|c| c.row == row).collect();
    cells.sort_by_key(|c| c.col);
    cells.iter().map(|c| c.text.clone()).collect()
}

#[test]
fn 표_목록() {
    let t = Template::open(&fixture("Table.hwpx")).unwrap();
    let info = score_table(&t);
    assert_eq!((info.rows, info.cols, info.visible_cols), (6, 4, 4));
    assert_eq!(row_texts(&info, 0), ["이름", "국어", "영어", "수학"]);
}

fn check(n: usize, expect_rows: u16) {
    let mut t = Template::open(&fixture("Table.hwpx")).unwrap();
    let data = serde_json::json!({ "성적": rows(n) }).to_string();
    let report = t.fill_json(&data).unwrap();
    let r = &report.tables["성적"];
    assert_eq!(r.template_rows, 4);
    assert!(r.unknown_keys.is_empty(), "{:?}", r.unknown_keys);
    assert!(report.unknown_keys.is_empty(), "{:?}", report.unknown_keys);
    assert_eq!(r.filled, n * 4);

    for fmt in [OutputFormat::Hwpx, OutputFormat::Hwp] {
        let again = Template::open(&t.save(fmt).unwrap()).unwrap();
        let info = score_table(&again);
        assert_eq!(info.rows, expect_rows, "{fmt:?}");
        for i in 0..n {
            assert_eq!(
                row_texts(&info, 1 + i as u16),
                [
                    format!("학생{i}"),
                    (90 + i).to_string(),
                    i.to_string(),
                    "-".into()
                ],
                "{fmt:?} 행 {i}"
            );
        }
        assert_eq!(
            row_texts(&info, expect_rows - 1)[0],
            "합계",
            "{fmt:?} 합계 행이 마지막에 남아야 함"
        );
    }
}

#[test]
fn 반복행_같은_수() {
    check(4, 6);
}

#[test]
fn 반복행_늘리기() {
    check(30, 32);
}

#[test]
fn 반복행_줄이기() {
    check(2, 4);
}

#[test]
fn 남는_행_비워_두기() {
    let mut t = Template::open(&fixture("Table.hwpx")).unwrap();
    let data =
        serde_json::json!({ "성적": {"rows": rows(1), "keep_extra_rows": true} }).to_string();
    let report = t.fill_json(&data).unwrap();
    assert_eq!(report.tables["성적"].removed, 0);
    let info = score_table(&t);
    assert_eq!(info.rows, 6);
    assert_eq!(row_texts(&info, 1)[0], "학생0");
    assert_eq!(row_texts(&info, 2), ["", "", "", ""]);
}

#[test]
fn 모르는_열_키_보고() {
    let mut t = Template::open(&fixture("Table.hwpx")).unwrap();
    let data = serde_json::json!({ "성적": [{"name": "A", "art": 1}], "없는표": [{"zzz": 1}] })
        .to_string();
    let report = t.fill_json(&data).unwrap();
    assert_eq!(report.unknown_keys, ["성적.art", "없는표"]);
}

#[test]
fn pdf도_된다() {
    let mut t = Template::open(&fixture("Table.hwpx")).unwrap();
    t.fill_json(&serde_json::json!({ "성적": rows(40) }).to_string())
        .unwrap();
    let before = Template::open(&fixture("Table.hwpx")).unwrap().page_count();
    assert!(t.page_count() >= before);
    assert!(t.save(OutputFormat::Pdf).unwrap().starts_with(b"%PDF"));
}

/// 속도 측정용: cargo test --release --test table -- --ignored --nocapture 속도
#[test]
#[ignore]
fn 속도() {
    for n in [100, 300] {
        let mut t = Template::open(&fixture("Table.hwpx")).unwrap();
        let s = std::time::Instant::now();
        t.fill_json(&serde_json::json!({ "성적": rows(n) }).to_string())
            .unwrap();
        eprintln!("{n}행 채우기 {:?}", s.elapsed());
    }
}
