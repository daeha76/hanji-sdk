//! 이름 붙은 표 셀에 그림 넣기 (도장·서명·로고·사진).
//!
//! 셀은 이름(한글: 셀 속성 → 필드 이름)으로 찾는다. 그림은 셀 문단 안에 넣어서 행 높이·
//! 쪽 나눔에서 셀과 함께 움직인다(한글에서 셀 안 커서로 그림을 넣은 것과 같은 구조).

use crate::{table, Error, Result};
use rhwp::DocumentCore;
use serde::Deserialize;

/// 1mm = 7200/25.4 HWPUNIT
const HU_PER_MM: f64 = 7200.0 / 25.4;

/// 그림 옵션. 크기를 안 주면 셀 안쪽에 비율을 지켜 꽉 맞춘다.
/// 한쪽만 주면 다른 쪽은 그림 비율로 정한다.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ImageOptions {
    pub width_mm: Option<f64>,
    pub height_mm: Option<f64>,
    /// 셀 글자를 지우지 않고 그림을 그 위에 얹는다 (예: 이름 위에 도장)
    pub keep_text: bool,
}

/// 그림 형식(확장자)과 픽셀 크기
fn probe(data: &[u8]) -> Result<(&'static str, u32, u32)> {
    let ext = match imagesize::image_type(data) {
        Ok(imagesize::ImageType::Png) => "png",
        Ok(imagesize::ImageType::Jpeg) => "jpg",
        Ok(imagesize::ImageType::Gif) => "gif",
        Ok(imagesize::ImageType::Bmp) => "bmp",
        _ => return Err(Error::Data("그림은 PNG·JPEG·GIF·BMP여야 해요".into())),
    };
    let size = imagesize::blob_size(data)
        .map_err(|e| Error::Data(format!("그림 크기를 읽지 못했어요: {e}")))?;
    if size.width == 0 || size.height == 0 {
        return Err(Error::Data("그림 크기가 0이에요".into()));
    }
    Ok((ext, size.width as u32, size.height as u32))
}

/// 상자(box_w×box_h) 안에 비율을 지켜 맞춘 크기
fn fit(px_w: u32, px_h: u32, box_w: f64, box_h: f64) -> (f64, f64) {
    let ratio = px_h as f64 / px_w as f64;
    if box_w * ratio <= box_h {
        (box_w, box_w * ratio)
    } else {
        (box_h / ratio, box_h)
    }
}

pub(crate) fn set_cell_image(
    core: &mut DocumentCore,
    name: &str,
    occurrence: usize,
    data: &[u8],
    opts: &ImageOptions,
) -> Result<()> {
    let (ext, px_w, px_h) = probe(data)?;

    let fields = core.collect_all_fields();
    let fi = fields
        .iter()
        .filter(|f| f.field.ctrl_id == 0 && f.field.field_name() == Some(name))
        .nth(occurrence)
        .ok_or_else(|| Error::Fill(format!("이름이 '{name}'[{occurrence}]인 셀이 없어요")))?;
    let (addr, cell_idx) = table::field_cell(fi)
        .ok_or_else(|| Error::Fill(format!("'{name}'은 글상자 안 셀이라 아직 지원하지 않아요")))?;

    // 셀 안쪽 크기 (HWPUNIT)
    let (inner_w, inner_h) = {
        let t =
            table::table_at(core, &addr).ok_or_else(|| Error::Fill("표를 찾지 못했어요".into()))?;
        let c = t
            .cells
            .get(cell_idx)
            .ok_or_else(|| Error::Fill("셀을 찾지 못했어요".into()))?;
        let pad = if c.apply_inner_margin {
            &c.padding
        } else {
            &t.padding
        };
        // 저장된 셀 높이는 최소 높이라 실제(글자에 맞춰 늘어난) 높이보다 작을 수 있다.
        // 조판 결과의 셀 상자 높이와 비교해 큰 쪽을 쓴다.
        let rendered_h = rendered_cell_height(core, &addr, c.row, c.col).unwrap_or(0.0);
        let w = c.width as f64 - pad.left as f64 - pad.right as f64;
        let h = (c.height as f64).max(rendered_h) - pad.top as f64 - pad.bottom as f64;
        (w.max(HU_PER_MM), h.max(HU_PER_MM))
    };
    let ratio = px_h as f64 / px_w as f64;
    let (w, h) = match (opts.width_mm, opts.height_mm) {
        (Some(w), Some(h)) => (w * HU_PER_MM, h * HU_PER_MM),
        (Some(w), None) => (w * HU_PER_MM, w * HU_PER_MM * ratio),
        (None, Some(h)) => (h * HU_PER_MM / ratio, h * HU_PER_MM),
        (None, None) => fit(px_w, px_h, inner_w, inner_h),
    };
    if !(w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0) {
        return Err(Error::Data("그림 크기가 올바르지 않아요".into()));
    }

    if !opts.keep_text {
        core.set_field_value_by_name_at(name, field_occurrence(core, name, &addr, cell_idx), "")
            .map_err(|e| Error::Fill(e.to_string()))?;
    }

    // 셀 경로: 바깥 표들 + 이 셀의 첫 문단
    let mut path = addr.chain.clone();
    if let Some(last) = path.last_mut() {
        (last.1, last.2) = (cell_idx, 0);
    }
    core.insert_picture_in_cell_native(
        addr.section,
        addr.para,
        0,
        &path,
        data,
        w.round() as u32,
        h.round() as u32,
        px_w,
        px_h,
        ext,
        name,
        None,
        None,
    )
    .map_err(|e| Error::Fill(e.to_string()))?;
    Ok(())
}

/// 조판된 셀 상자 높이 (HWPUNIT). 렌더 좌표는 96dpi 픽셀(1px = 75 HWPUNIT).
fn rendered_cell_height(
    core: &DocumentCore,
    addr: &table::TableAddr,
    row: u16,
    col: u16,
) -> Option<f64> {
    let path: Vec<serde_json::Value> = addr
        .chain
        .iter()
        .map(|&(c, cell, para)| serde_json::json!({"controlIndex": c, "cellIndex": cell, "cellParaIndex": para}))
        .collect();
    let json = core
        .get_table_cell_bboxes_by_path_native(
            addr.section,
            addr.para,
            &serde_json::Value::Array(path).to_string(),
        )
        .ok()?;
    let cells: Vec<serde_json::Value> = serde_json::from_str(&json).ok()?;
    cells
        .iter()
        .filter(|c| c["row"] == row && c["col"] == col)
        .filter_map(|c| c["h"].as_f64())
        .reduce(f64::max) // 쪽 경계에서 나뉜 셀은 큰 조각
        .map(|px| px * 75.0)
}

/// 같은 이름 필드 전체(셀·누름틀) 안에서 이 셀 필드의 순번
fn field_occurrence(
    core: &DocumentCore,
    name: &str,
    addr: &table::TableAddr,
    cell_idx: usize,
) -> usize {
    core.collect_all_fields()
        .iter()
        .filter(|f| f.field.field_name() == Some(name))
        .position(|f| {
            f.field.ctrl_id == 0 && table::field_cell(f).as_ref() == Some(&(addr.clone(), cell_idx))
        })
        .unwrap_or(0)
}
