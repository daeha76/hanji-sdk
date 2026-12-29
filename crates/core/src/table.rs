//! 표: 목록 조회와 반복 행 채우기.
//!
//! 규칙(docs/phase1-design.md, PR #1)
//! - 표와 행은 **셀 이름**(한글: 셀 속성 → 필드 이름) 또는 셀 안 누름틀 이름으로 찾는다.
//!   격자 열 번호는 쓰지 않는다. 셀 크기를 조절한 서식에는 폭 0인 보이지 않는 격자 칸이
//!   남을 수 있기 때문이다(hantarae fc49586).
//! - 반복 구간 = 데이터 키가 처음 나오는 행부터, 같은 이름 배치가 이어지는 행들.
//!   데이터가 많으면 구간 마지막 행을 복제해 늘리고, 적으면 남는 행을 지운다
//!   (`keep_extra_rows`면 비워 둔다).
//!
//! [`TableAddr`]는 표 하나를 가리키는 주소다. 나중에 다른 표를 참조하는 기능(표 계산식,
//! 표끼리 연결 등)도 이 주소와 [`TableInfo`]를 바탕으로 붙인다.

use crate::{Error, Result};
use rhwp::document_core::queries::field_query::NestedEntry;
use rhwp::model::control::Control;
use rhwp::model::table::{Cell, Table};
use rhwp::DocumentCore;
use serde::Serialize;
use std::collections::BTreeMap;

/// 문서 안 표 하나의 주소.
///
/// `chain`의 각 항목은 (컨트롤 번호, 셀 번호, 셀 안 문단 번호)다. 마지막 항목의 컨트롤
/// 번호가 이 표이고, 그 앞 항목들은 표를 품은 바깥 표의 셀을 따라 내려간 길이다
/// (마지막 항목의 셀·문단 번호는 쓰지 않는다).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct TableAddr {
    pub section: usize,
    /// 구역 본문에서 바깥 표를 품은 문단 번호
    pub para: usize,
    pub chain: Vec<(usize, usize, usize)>,
}

/// 표 셀 하나
#[derive(Debug, Clone, Serialize)]
pub struct CellInfo {
    pub row: u16,
    /// 격자 열 번호 (폭 0 칸 포함)
    pub col: u16,
    /// 눈에 보이는 열 번호 (폭 0 격자 칸을 뺀 번호)
    pub visible_col: u16,
    pub row_span: u16,
    pub col_span: u16,
    /// 셀 이름 (없으면 None)
    pub name: Option<String>,
    /// 셀 글자 (문단은 줄바꿈으로 잇는다)
    pub text: String,
    /// 셀 문단 안 그림 수
    pub pictures: usize,
}

/// 표 하나의 요약
#[derive(Debug, Clone, Serialize)]
pub struct TableInfo {
    pub addr: TableAddr,
    pub rows: u16,
    /// 격자 열 수 (폭 0 칸 포함)
    pub cols: u16,
    /// 눈에 보이는 열 수
    pub visible_cols: u16,
    pub cells: Vec<CellInfo>,
}

/// 반복 행 채우기 옵션
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct RowsOptions {
    /// 데이터가 반복 구간보다 적을 때 남는 행을 지우지 않고 비워 둔다
    /// (줄 수가 정해진 인쇄 서식용)
    pub keep_extra_rows: bool,
}

/// 반복 행 채우기 결과
#[derive(Debug, Clone, Default, Serialize)]
pub struct RowsReport {
    /// 채운 데이터 행 수
    pub rows: usize,
    /// 서식에 원래 있던 반복 구간 행 수
    pub template_rows: usize,
    /// 복제해 늘린 행 수
    pub added: usize,
    /// 지운 행 수
    pub removed: usize,
    /// 넣은 값 수
    pub filled: usize,
    /// 그 표의 반복 행에서 찾지 못한 키
    pub unknown_keys: Vec<String>,
}

pub(crate) fn table_at<'a>(core: &'a DocumentCore, addr: &TableAddr) -> Option<&'a Table> {
    let mut para = core
        .document()
        .sections
        .get(addr.section)?
        .paragraphs
        .get(addr.para)?;
    let (last, outer) = addr.chain.split_last()?;
    for &(ctrl, cell, cpara) in outer {
        let Control::Table(t) = para.controls.get(ctrl)? else {
            return None;
        };
        para = t.cells.get(cell)?.paragraphs.get(cpara)?;
    }
    match para.controls.get(last.0)? {
        Control::Table(t) => Some(t),
        _ => None,
    }
}

fn table_at_mut<'a>(core: &'a mut DocumentCore, addr: &TableAddr) -> Option<&'a mut Table> {
    let section = core.document_mut().sections.get_mut(addr.section)?;
    section.raw_stream = None; // 구조가 바뀌므로 원본 스트림 재사용 금지
    let mut para = section.paragraphs.get_mut(addr.para)?;
    let (last, outer) = addr.chain.split_last()?;
    for &(ctrl, cell, cpara) in outer {
        let Control::Table(t) = para.controls.get_mut(ctrl)? else {
            return None;
        };
        para = t.cells.get_mut(cell)?.paragraphs.get_mut(cpara)?;
    }
    match para.controls.get_mut(last.0)? {
        Control::Table(t) => Some(t),
        _ => None,
    }
}

/// 필드(셀 이름 또는 셀 안 누름틀)가 든 표와 셀 번호. 표 밖이거나 글상자 안이면 None.
pub(crate) fn field_cell(
    fi: &rhwp::document_core::queries::field_query::FieldInfo,
) -> Option<(TableAddr, usize)> {
    let mut chain = Vec::new();
    for e in &fi.location.nested_path {
        match e {
            NestedEntry::TableCell {
                control_index,
                cell_index,
                para_index,
            } => chain.push((*control_index, *cell_index, *para_index)),
            NestedEntry::TextBox { .. } => return None,
        }
    }
    let last = chain.last_mut()?;
    let cell = last.1;
    // 주소는 표만 가리키게 마지막 항목의 셀·문단 번호를 0으로 고정한다
    (last.1, last.2) = (0, 0);
    Some((
        TableAddr {
            section: fi.location.section_index,
            para: fi.location.para_index,
            chain,
        },
        cell,
    ))
}

/// 격자 열마다 폭이 0이 아닌지에 따라 보이는 열 번호를 매긴다.
fn visible_cols(t: &Table) -> (Vec<u16>, u16) {
    let widths = t.get_column_widths();
    let mut map = Vec::with_capacity(widths.len());
    let mut n = 0u16;
    for w in &widths {
        map.push(n);
        if *w > 0 {
            n += 1;
        }
    }
    (map, n)
}

fn info(addr: TableAddr, t: &Table) -> TableInfo {
    let (vmap, vcount) = visible_cols(t);
    TableInfo {
        rows: t.row_count,
        cols: t.col_count,
        visible_cols: vcount,
        cells: t
            .cells
            .iter()
            .map(|c| CellInfo {
                row: c.row,
                col: c.col,
                visible_col: vmap.get(c.col as usize).copied().unwrap_or(c.col),
                row_span: c.row_span,
                col_span: c.col_span,
                name: c.field_name.clone().filter(|n| !n.is_empty()),
                text: c
                    .paragraphs
                    .iter()
                    .map(|p| p.text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                pictures: c
                    .paragraphs
                    .iter()
                    .flat_map(|p| &p.controls)
                    .filter(|ctl| matches!(ctl, Control::Picture(_)))
                    .count(),
            })
            .collect(),
        addr,
    }
}

fn walk_tables(
    paras: &[rhwp::model::paragraph::Paragraph],
    section: usize,
    top_para: Option<usize>,
    prefix: &[(usize, usize, usize)],
    out: &mut Vec<TableInfo>,
) {
    for (pi, p) in paras.iter().enumerate() {
        for (ci, ctl) in p.controls.iter().enumerate() {
            let Control::Table(t) = ctl else { continue };
            let para = top_para.unwrap_or(pi);
            let mut chain = prefix.to_vec();
            if let Some(last) = chain.last_mut() {
                last.2 = pi; // 바깥 셀 안 문단 번호
            }
            chain.push((ci, 0, 0));
            out.push(info(
                TableAddr {
                    section,
                    para,
                    chain: chain.clone(),
                },
                t,
            ));
            for (cell_i, cell) in t.cells.iter().enumerate() {
                let mut inner = chain.clone();
                inner.last_mut().unwrap().1 = cell_i;
                walk_tables(&cell.paragraphs, section, Some(para), &inner, out);
            }
        }
    }
}

/// 문서의 모든 표 (문서 순서, 표 안 표 포함). 글상자 안 표는 아직 뺀다.
pub(crate) fn tables(core: &DocumentCore) -> Vec<TableInfo> {
    let mut out = Vec::new();
    for (si, s) in core.document().sections.iter().enumerate() {
        walk_tables(&s.paragraphs, si, None, &[], &mut out);
    }
    out
}

/// 행 하나의 이름 배치: (열, 이름) 목록. 이름 있는 셀만, 그 행에서 시작하는 한 행짜리 셀만.
fn row_signature(t: &Table, row: u16) -> Vec<(u16, String)> {
    let mut sig: Vec<(u16, String)> = t
        .cells
        .iter()
        .filter(|c| c.row == row && c.row_span == 1)
        .filter_map(|c| {
            c.field_name
                .clone()
                .filter(|n| !n.is_empty())
                .map(|n| (c.col, n))
        })
        .collect();
    sig.sort();
    sig
}

/// 복제한 셀 문단의 누름틀 아이디를 새로 매기고 문단 instanceId를 지운다.
fn renumber(cell: &mut Cell, next_id: &mut u32) {
    for p in &mut cell.paragraphs {
        if p.raw_header_extra.len() >= 10 {
            p.raw_header_extra[6..10].copy_from_slice(&[0, 0, 0, 0]);
        }
        for ctl in &mut p.controls {
            if let Control::Field(f) = ctl {
                f.field_id = *next_id;
                *next_id += 1;
            }
        }
    }
}

fn max_field_id(core: &DocumentCore) -> u32 {
    core.collect_all_fields()
        .iter()
        .map(|f| f.field.field_id)
        .max()
        .unwrap_or(0)
}

/// `rows`(키 → 값 객체의 배열)로 반복 행을 채운다.
pub(crate) fn fill_rows(
    core: &mut DocumentCore,
    rows: &[serde_json::Map<String, serde_json::Value>],
    opts: &RowsOptions,
) -> Result<Option<RowsReport>> {
    // 1) 데이터 키 (첫 등장 순서)
    let mut keys: Vec<&str> = Vec::new();
    for r in rows {
        for k in r.keys() {
            if !keys.contains(&k.as_str()) {
                keys.push(k);
            }
        }
    }
    if keys.is_empty() {
        return Ok(None);
    }

    // 2) 키가 처음 나오는 표 셀 → 표와 시작 행
    let fields = core.collect_all_fields();
    let Some((addr, first_row)) = fields.iter().find_map(|fi| {
        let name = fi.field.field_name()?;
        if !keys.contains(&name) {
            return None;
        }
        let (addr, cell) = field_cell(fi)?;
        let row = table_at(core, &addr)?.cells.get(cell)?.row;
        Some((addr, row))
    }) else {
        return Ok(None);
    };

    // 3) 반복 구간 = 시작 행과 이름 배치가 같은 연속 행
    let (block_len, template_rows, row_count) = {
        let t = table_at(core, &addr).ok_or_else(|| Error::Fill("표를 찾지 못했어요".into()))?;
        let sig = row_signature(t, first_row);
        let mut n = 1u16;
        while first_row + n < t.row_count && row_signature(t, first_row + n) == sig {
            n += 1;
        }
        (n, n as usize, t.row_count)
    };
    let mut report = RowsReport {
        rows: rows.len(),
        template_rows,
        ..Default::default()
    };

    // 4) 행 수 맞추기 (모델 직접 수정 후 한 번에 재구성)
    let want = rows.len();
    let have = block_len as usize;
    if want > have {
        let mut next_id = max_field_id(core) + 1;
        let t =
            table_at_mut(core, &addr).ok_or_else(|| Error::Fill("표를 찾지 못했어요".into()))?;
        let src_row = first_row + block_len - 1;
        let template: Vec<Cell> = t
            .cells
            .iter()
            .filter(|c| c.row == src_row && c.row_span == 1)
            .cloned()
            .collect();
        for i in 0..(want - have) {
            let at = src_row + i as u16;
            t.insert_row(at, true).map_err(Error::Fill)?;
            let new_row = at + 1;
            for c in t.cells.iter_mut().filter(|c| c.row == new_row) {
                let Some(tpl) = template
                    .iter()
                    .find(|x| x.col == c.col && x.col_span == c.col_span)
                else {
                    continue;
                };
                let (row, col, w, h) = (c.row, c.col, c.width, c.height);
                *c = tpl.clone();
                c.row = row;
                c.col = col;
                c.width = w;
                c.height = h;
                renumber(c, &mut next_id);
            }
        }
        report.added = want - have;
    } else if want < have && !opts.keep_extra_rows {
        let t =
            table_at_mut(core, &addr).ok_or_else(|| Error::Fill("표를 찾지 못했어요".into()))?;
        // 표에 행이 하나뿐이면 지울 수 없다 → 비워 둔다
        let removable = (have - want).min(row_count as usize - 1);
        for i in 0..removable as u16 {
            t.delete_row(first_row + block_len - 1 - i)
                .map_err(Error::Fill)?;
        }
        report.removed = removable;
    }
    if report.added > 0 || report.removed > 0 {
        let doc = core.document().clone();
        core.set_document(doc);
    }

    // 5) 행별 값 넣기: 구간 안 필드의 (이름, 순번)을 행 번호로 묶는다
    let block_rows = (want.max(have) - report.removed) as u16;
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut slots: Vec<(u16, String, usize)> = Vec::new(); // (구간 안 행, 이름, 순번)
    for fi in core.collect_all_fields() {
        let Some(name) = fi.field.field_name().filter(|n| !n.is_empty()) else {
            continue;
        };
        let n = seen.entry(name.to_string()).or_insert(0);
        let occ = *n;
        *n += 1;
        let Some((a, cell)) = field_cell(&fi) else {
            continue;
        };
        if a != addr {
            continue;
        }
        let Some(row) = table_at(core, &a)
            .and_then(|t| t.cells.get(cell))
            .map(|c| c.row)
        else {
            continue;
        };
        if row >= first_row && row < first_row + block_rows && keys.contains(&name) {
            slots.push((row - first_row, name.to_string(), occ));
        }
    }
    for k in &keys {
        if !slots.iter().any(|(_, n, _)| n == k) {
            report.unknown_keys.push(k.to_string());
        }
    }
    for (row, name, occ) in slots {
        let text = match rows.get(row as usize).and_then(|r| r.get(&name)) {
            Some(v) => crate::scalar_text(v)?,
            None => String::new(), // 데이터가 없는 칸·남겨 둔 행은 비운다
        };
        core.set_field_value_by_name_at(&name, occ, &text)
            .map_err(|e| Error::Fill(e.to_string()))?;
        if (row as usize) < want {
            report.filled += 1;
        }
    }
    Ok(Some(report))
}

/// 서식 준비: 표를 찾는 방법.
///
/// - `"#3"` → [`tables`] 목록의 3번째(0부터) 표
/// - 그 밖의 글자 → 셀 글자에 그 글자가 든 첫 표 (빈칸은 무시하고 비교)
pub(crate) fn find_table(all: &[TableInfo], selector: &str) -> Option<usize> {
    if let Some(n) = selector
        .strip_prefix('#')
        .and_then(|s| s.parse::<usize>().ok())
    {
        return (n < all.len()).then_some(n);
    }
    let squash = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let needle = squash(selector);
    all.iter()
        .position(|t| t.cells.iter().any(|c| squash(&c.text).contains(&needle)))
}

/// 서식 준비: (행, 열) 칸에 셀 이름을 붙인다. 이미 있던 이름은 바꾼다.
/// 행·열은 [`CellInfo::row`]·[`CellInfo::col`](격자 번호, 합친 셀은 왼쪽 위 칸)이다.
pub(crate) fn name_cell(
    core: &mut DocumentCore,
    addr: &TableAddr,
    row: u16,
    col: u16,
    name: &str,
) -> Result<()> {
    let t = table_at_mut(core, addr)
        .ok_or_else(|| Error::Fill(format!("표를 찾지 못했어요: {addr:?}")))?;
    let cell = t
        .cells
        .iter_mut()
        .find(|c| c.row == row && c.col == col)
        .ok_or_else(|| Error::Data(format!("\"{name}\": ({row}, {col}) 칸이 표에 없어요")))?;
    cell.field_name = Some(name.to_string()).filter(|n| !n.is_empty());
    Ok(())
}
