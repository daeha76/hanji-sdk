//! 예제 서식 `examples/templates/견적서.hwpx`를 만든다. 서식 모양을 바꿀 때만 실행한다.
//!
//!   cargo run -p hantarae-sdk-core --example make_quote_template -- examples/templates/견적서.hwpx
//!
//! 실제 서식은 한글에서 그리면 된다. 여기서는 저작권 걱정 없는 예제가 필요해 코드로 그린다.

use hantarae_sdk_core::{OutputFormat, Template};
use rhwp::DocumentCore;

const WIDTHS_INFO: [u32; 4] = [6000, 15260, 6000, 15260];
const WIDTHS_ITEMS: [u32; 5] = [15520, 8000, 5000, 7000, 7000];

struct Cell(&'static str, &'static str); // 글자, 정렬

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args().nth(1).ok_or("출력 경로를 주세요")?;
    let mut core = DocumentCore::new_empty();
    core.create_blank_document_native()?;

    let title = "견  적  서";
    core.insert_text_native(0, 0, 0, title)?;
    core.insert_paragraph_native(0, 1)?;
    core.apply_char_format_native(
        0,
        0,
        0,
        title.chars().count(),
        r#"{"fontSize":2200,"bold":true}"#,
    )?;
    core.apply_para_format_native(0, 0, r#"{"alignment":"center","spacingAfter":1200}"#)?;

    let label = |s| Cell(s, "center");
    let blank = || Cell("", "left");
    table(
        &mut core,
        &WIDTHS_INFO,
        &[
            [label("거래처"), blank(), label("등록번호"), blank()],
            [label("견적번호"), blank(), label("상호"), blank()],
            [label("견적일"), blank(), label("대표자"), blank()],
            [label("담당자"), blank(), label("전화"), blank()],
        ],
    )?;

    let last = core.document().sections[0].paragraphs.len();
    core.insert_paragraph_native(0, last)?;
    let note = "아래와 같이 견적합니다. (금액 단위: 원)";
    core.insert_text_native(0, last, 0, note)?;
    core.apply_para_format_native(0, last, r#"{"spacingBefore":1000,"spacingAfter":400}"#)?;
    core.insert_paragraph_native(0, last + 1)?;

    let num = || Cell("", "right");
    let control = table(
        &mut core,
        &WIDTHS_ITEMS,
        &[
            ["품명", "규격", "수량", "단가", "금액"].map(label),
            [blank(), Cell("", "center"), num(), num(), num()],
            [label("합계"), blank(), blank(), blank(), num()],
        ],
    )?;
    core.merge_table_cells_native(0, control.0, control.1, 2, 0, 2, 3)?;

    let mut t = Template::open(&core.export_hwpx_native()?)?;
    t.name_cells_json(
        r#"{
        "등록번호": {
            "거래처": [0, 1], "견적번호": [1, 1], "견적일": [2, 1], "담당자": [3, 1],
            "공급자_등록번호": [0, 3], "공급자_상호": [1, 3], "공급자_대표자": [2, 3], "공급자_전화": [3, 3]
        },
        "품명": {
            "품명": [1, 0], "규격": [1, 1], "수량": [1, 2], "단가": [1, 3], "금액": [1, 4],
            "합계금액": [2, 4]
        }
    }"#,
    )?;
    std::fs::write(&out, t.save(OutputFormat::Hwpx)?)?;
    println!("{out}: 이름 {}개", t.fields().len());
    Ok(())
}

/// 마지막 문단에 표를 넣고 (문단, 컨트롤) 번호를 돌려준다.
fn table<const C: usize>(
    core: &mut DocumentCore,
    widths: &[u32; C],
    rows: &[[Cell; C]],
) -> Result<(usize, usize), Box<dyn std::error::Error>> {
    let para = core.document().sections[0].paragraphs.len() - 1;
    let heights = vec![2200u32; rows.len()];
    let made = core.create_table_ex_native(
        0,
        para,
        0,
        rows.len() as u16,
        C as u16,
        true, // 글자처럼 취급: 열 폭·행 높이를 그대로 쓴다
        Some(widths),
        Some(&heights),
    )?;
    let made: serde_json::Value = serde_json::from_str(&made)?;
    let idx = |k: &str| {
        made[k]
            .as_u64()
            .map(|n| n as usize)
            .ok_or(format!("{made}"))
    };
    let (para, control) = (idx("paraIdx")?, idx("controlIdx")?);
    for (i, Cell(text, align)) in rows.iter().flatten().enumerate() {
        if !text.is_empty() {
            core.insert_text_in_cell_native(0, para, control, i, 0, 0, text)?;
            core.apply_char_format_in_cell_native(
                0,
                para,
                control,
                i,
                0,
                0,
                text.chars().count(),
                r#"{"bold":true}"#,
            )?;
        }
        core.apply_para_format_in_cell_native(
            0,
            para,
            control,
            i,
            0,
            &format!(r#"{{"alignment":"{align}"}}"#),
        )?;
    }
    Ok((para, control))
}
