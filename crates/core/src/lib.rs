//! hantarae-sdk-core — 서식(HWP/HWPX) + 데이터 → HWPX/HWP/PDF.
//!
//! 흐름: [`Template::open`] → [`Template::fill_json`] → [`Template::save`].
//! 조판·렌더·직렬화는 rhwp가 하고, 이 크레이트는 다음만 책임진다.
//! - 데이터(JSON)를 누름틀 이름에 맞춰 넣는 규칙
//! - 무엇이 채워졌고 무엇이 빠졌는지 알려 주는 보고서
//! - HWP/HWPX 저장 직후 다시 열어 보는 검증

use rhwp::DocumentCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

mod fonts;
pub use fonts::{FontUse, PdfFontReport, UsedFace};
mod image;
mod table;
pub use image::ImageOptions;
pub use table::{CellInfo, RowsOptions, RowsReport, TableAddr, TableInfo};

/// 입력 파일 형식 (내용의 매직 바이트로 판별)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceFormat {
    Hwp,
    Hwpx,
}

const CFB_MAGIC: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
const ZIP_MAGIC: [u8; 4] = [b'P', b'K', 0x03, 0x04];

impl SourceFormat {
    pub fn detect(data: &[u8]) -> Option<Self> {
        if data.starts_with(&CFB_MAGIC) {
            Some(Self::Hwp)
        } else if data.starts_with(&ZIP_MAGIC) {
            Some(Self::Hwpx)
        } else {
            None
        }
    }
}

/// 출력 형식
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Hwpx,
    Hwp,
    Pdf,
}

impl OutputFormat {
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "hwpx" => Some(Self::Hwpx),
            "hwp" => Some(Self::Hwp),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }
}

/// SDK 오류. 바인딩에서는 `code()`로 종류를 가른다.
#[derive(Debug)]
pub enum Error {
    /// HWP/HWPX가 아니거나 엔진이 열지 못함
    Open(String),
    /// 채울 데이터 형식이 잘못됨
    Data(String),
    /// 엔진이 값을 넣지 못함
    Fill(String),
    /// 저장 바이트 생성 실패
    Save(String),
    /// 저장본을 다시 열었더니 깨졌거나 내용이 다름
    Verify(String),
}

impl Error {
    pub fn code(&self) -> i32 {
        match self {
            Error::Open(_) => 10,
            Error::Data(_) => 20,
            Error::Fill(_) => 30,
            Error::Save(_) => 40,
            Error::Verify(_) => 50,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Open(m) => write!(f, "서식을 열 수 없어요: {m}"),
            Error::Data(m) => write!(f, "데이터 형식 오류: {m}"),
            Error::Fill(m) => write!(f, "값을 넣지 못했어요: {m}"),
            Error::Save(m) => write!(f, "저장 실패: {m}"),
            Error::Verify(m) => write!(f, "저장본 검증 실패: {m}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// 서식 안의 누름틀(또는 셀 이름) 하나
#[derive(Debug, Clone, Serialize)]
pub struct FieldEntry {
    pub name: String,
    /// 같은 이름 중 몇 번째인지 (0부터, 문서 순서)
    pub occurrence: usize,
    /// 지금 들어 있는 값
    pub value: String,
    /// 누름틀 안내문
    pub guide: String,
    /// 표 셀 이름(가상 필드)이면 true, 문단 안 누름틀이면 false
    pub cell: bool,
}

/// `fill_json` 결과 보고서
#[derive(Debug, Clone, Default, Serialize)]
pub struct FillReport {
    /// 실제로 넣은 값의 수
    pub filled: usize,
    /// 데이터에는 있는데 서식에 없는 키 (오타 의심)
    pub unknown_keys: Vec<String>,
    /// 서식에는 있는데 데이터가 주지 않은 누름틀 이름
    pub unfilled_fields: Vec<String>,
    /// 배열 값이 서식의 같은 이름 개수보다 많아 버린 개수 (키별)
    pub overflow: BTreeMap<String, usize>,
    /// 반복 행으로 채운 표 (데이터 키별)
    pub tables: BTreeMap<String, RowsReport>,
    /// 그림을 넣은 셀 수 (셀 이름별)
    pub images: BTreeMap<String, usize>,
    /// `"$replace"`로 바꾼 글자 자리 수
    pub replaced: usize,
}

/// PDF 저장 옵션. 서버(특히 리눅스)에 한글 글꼴이 없을 때 글꼴 폴더를 지정한다.
///
/// 글꼴 탐색 순서: `font_dirs` → 환경변수 `RHWP_FONT_PATH` → 시스템 글꼴.
///
/// 주의(rhwp 0.9.2 실측): 문서 글꼴 이름 목록(예: 함초롬돋움, 맑은 고딕, Noto Sans KR,
/// Noto Sans CJK KR, Pretendard …)에 있는 글꼴이 하나라도 있어야 그 글꼴로 찍힌다.
/// 목록에 없는 글꼴(예: 나눔고딕)을 `fallback_*`로 지정해도 실제로는 시스템의 아무
/// 한글 글꼴이 먼저 잡힐 수 있다. 서버에는 Noto Sans/Serif CJK KR(OFL)을 두는 것을 권장한다.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PdfOptions {
    /// 먼저 찾아볼 글꼴 폴더 (예: `/opt/fonts`)
    pub font_dirs: Vec<String>,
    /// 문서 글꼴이 없을 때 쓸 명조 계열 글꼴 이름 (예: "나눔명조")
    pub fallback_serif: Option<String>,
    /// 문서 글꼴이 없을 때 쓸 고딕 계열 글꼴 이름 (예: "나눔고딕")
    pub fallback_sans: Option<String>,
    /// 고정폭 대체 글꼴 이름
    pub fallback_mono: Option<String>,
    /// false면 글자를 도형으로 바꿔 메모리를 아끼지만 PDF에서 글자 선택·검색이 안 된다
    pub embed_text: bool,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            font_dirs: Vec::new(),
            fallback_serif: None,
            fallback_sans: None,
            fallback_mono: None,
            embed_text: true,
        }
    }
}

impl PdfOptions {
    fn to_rhwp(&self) -> rhwp::renderer::pdf::PdfExportOptions {
        let mut o = rhwp::renderer::pdf::PdfExportOptions::default();
        o.font_paths = self.font_dirs.iter().map(Into::into).collect();
        if let Some(f) = &self.fallback_serif {
            o.fallback_serif = f.clone();
        }
        if let Some(f) = &self.fallback_sans {
            o.fallback_sans = f.clone();
        }
        if let Some(f) = &self.fallback_mono {
            o.fallback_mono = f.clone();
        }
        o.embed_text = self.embed_text;
        o
    }
}

/// 열린 서식 하나
pub struct Template {
    core: DocumentCore,
    source: SourceFormat,
}

impl Template {
    /// 바이트에서 서식을 연다 (HWP 5.x 또는 HWPX).
    pub fn open(data: &[u8]) -> Result<Self> {
        let source = SourceFormat::detect(data)
            .ok_or_else(|| Error::Open("HWP/HWPX 형식이 아니에요".into()))?;
        let core = DocumentCore::from_bytes(data).map_err(|e| Error::Open(e.to_string()))?;
        Ok(Self { core, source })
    }

    pub fn source_format(&self) -> SourceFormat {
        self.source
    }

    pub fn page_count(&self) -> u32 {
        self.core.page_count()
    }

    /// 서식의 누름틀 목록 (문서 순서). 이름 없는 필드는 뺀다.
    pub fn fields(&self) -> Vec<FieldEntry> {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        self.core
            .collect_all_fields()
            .into_iter()
            .filter_map(|fi| {
                let name = fi.field.field_name()?.to_string();
                if name.is_empty() {
                    return None;
                }
                let n = seen.entry(name.clone()).or_insert(0);
                let occurrence = *n;
                *n += 1;
                Some(FieldEntry {
                    name,
                    occurrence,
                    value: fi.value.clone(),
                    guide: fi.field.guide_text().unwrap_or("").to_string(),
                    cell: fi.field.ctrl_id == 0,
                })
            })
            .collect()
    }

    /// 이름이 `name`인 누름틀 중 `occurrence`번째(0부터)에 값을 넣는다.
    pub fn set(&mut self, name: &str, occurrence: usize, value: &str) -> Result<()> {
        self.core
            .set_field_value_by_name_at(name, occurrence, value)
            .map(|_| ())
            .map_err(|e| Error::Fill(e.to_string()))
    }

    /// JSON 객체로 채운다.
    ///
    /// - `"키": "값"` → 그 이름의 **모든** 누름틀에 같은 값
    /// - `"키": ["a", "b"]` → 같은 이름의 누름틀에 문서 순서대로 하나씩
    /// - `"키": [{"품명": "A", "수량": 1}, ...]` → 표 반복 행. 객체의 키는 셀 이름(또는 셀 안
    ///   누름틀 이름)이고, `"키"`는 보고서에 쓰는 이름표일 뿐이다. 자세한 규칙은 [`Template::fill_rows`]
    /// - `"키": {"rows": [...], "keep_extra_rows": true}` → 옵션을 준 표 반복 행
    /// - `"키": {"image": "<base64>", "width_mm": 20}` → 이름이 `키`인 모든 셀에 그림
    ///   ([`ImageOptions`]: `width_mm`·`height_mm`·`keep_text`)
    /// - `"$replace": [{"table"?, "find", "with"}]` → 문장 속 글자 자리 바꾸기 ([`Template::replace_text`]).
    ///   `$`로 시작하는 키는 SDK 예약어다
    /// - 숫자·참/거짓은 글자로 바꿔 넣고, `null`은 건너뛴다
    ///
    /// 표 반복 행을 먼저 채운 뒤(행 수가 바뀌므로) 나머지 값을 넣는다.
    pub fn fill_json(&mut self, json: &str) -> Result<FillReport> {
        let value: Value = serde_json::from_str(json).map_err(|e| Error::Data(e.to_string()))?;
        let obj = value
            .as_object()
            .ok_or_else(|| Error::Data("최상위는 JSON 객체여야 해요".into()))?;

        let mut report = FillReport::default();
        let mut given: BTreeSet<String> = BTreeSet::new();

        // 0) 글자 자리 바꾸기 ("$replace"): 누름틀을 둘 수 없는 문장 속 자리 (예: "년    월    일")
        if let Some(spec) = obj.get("$replace") {
            report.replaced = self.replace_json(spec)?;
        }
        let obj: serde_json::Map<String, Value> = obj
            .iter()
            .filter(|(k, _)| !k.starts_with('$'))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let obj = &obj;

        // 1) 표 반복 행
        for (key, v) in obj {
            let Some((rows, opts)) = rows_spec(v)? else {
                continue;
            };
            match self.fill_rows(&rows, &opts)? {
                Some(r) => {
                    report.filled += r.filled;
                    for k in rows.iter().flat_map(|r| r.keys()) {
                        if !r.unknown_keys.contains(k) {
                            given.insert(k.clone());
                        }
                    }
                    report
                        .unknown_keys
                        .extend(r.unknown_keys.iter().map(|k| format!("{key}.{k}")));
                    report.tables.insert(key.clone(), r);
                }
                None => report.unknown_keys.push(key.clone()),
            }
        }

        // 2) 그림 (반복 행으로 늘어난 셀에도 들어가도록 표 다음에)
        for (key, v) in obj {
            let Some((data, opts)) = image_spec(v)? else {
                continue;
            };
            let n = self
                .fields()
                .iter()
                .filter(|f| f.cell && f.name == *key)
                .count();
            if n == 0 {
                report.unknown_keys.push(key.clone());
                continue;
            }
            for i in 0..n {
                self.set_cell_image(key, i, &data, &opts)?;
            }
            given.insert(key.clone());
            report.images.insert(key.clone(), n);
        }

        // 3) 일반 누름틀
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for f in self.fields() {
            *counts.entry(f.name).or_insert(0) += 1;
        }
        for (key, v) in obj {
            if report.tables.contains_key(key)
                || rows_spec(v)?.is_some()
                || image_spec(v)?.is_some()
            {
                continue;
            }
            let Some(&count) = counts.get(key) else {
                report.unknown_keys.push(key.clone());
                continue;
            };
            let values: Vec<String> = match v {
                Value::Null => continue,
                Value::Array(items) => items.iter().map(scalar_text).collect::<Result<_>>()?,
                other => vec![scalar_text(other)?; count],
            };
            given.insert(key.clone());
            for (i, text) in values.iter().enumerate().take(count) {
                self.set(key, i, text)?;
                report.filled += 1;
            }
            if values.len() > count {
                report.overflow.insert(key.clone(), values.len() - count);
            }
        }
        report.unfilled_fields = counts
            .keys()
            .filter(|k| !given.contains(*k))
            .cloned()
            .collect();
        Ok(report)
    }

    /// 이름이 `name`인 셀 중 `occurrence`번째(0부터, 셀 이름만 센다)에 그림을 넣는다.
    /// PNG·JPEG·GIF·BMP. 크기를 안 주면 셀 안쪽에 비율을 지켜 맞춘다.
    pub fn set_cell_image(
        &mut self,
        name: &str,
        occurrence: usize,
        data: &[u8],
        options: &ImageOptions,
    ) -> Result<()> {
        image::set_cell_image(&mut self.core, name, occurrence, data, options)
    }

    /// 서식의 모든 표 (문서 순서, 표 안 표 포함). 셀 이름·글자·보이는 열 번호를 준다.
    pub fn tables(&self) -> Vec<TableInfo> {
        table::tables(&self.core)
    }

    /// 표 반복 행을 채운다. `rows`의 각 객체가 한 행이고, 키는 셀 이름(또는 셀 안 누름틀 이름)이다.
    ///
    /// - 키가 처음 나오는 표 셀의 행부터, 이름 배치가 같은 연속 행이 반복 구간이다.
    /// - 데이터가 많으면 구간 마지막 행을 (글자 모양·테두리·고정 글자째) 복제해 늘린다.
    /// - 적으면 남는 행을 지운다. `keep_extra_rows`면 비워 둔다.
    /// - 열 번호가 아니라 이름으로 찾으므로 폭 0 격자 칸이 있는 서식에서도 맞는다.
    ///
    /// 키가 어느 표 셀에도 없으면 `Ok(None)`.
    pub fn fill_rows(
        &mut self,
        rows: &[serde_json::Map<String, Value>],
        options: &RowsOptions,
    ) -> Result<Option<RowsReport>> {
        table::fill_rows(&mut self.core, rows, options)
    }

    /// 글자 자리 바꾸기. `table`을 주면 그 표 안에서만(표를 찾는 말은 [`Template::name_cells_json`]과
    /// 같다), 안 주면 문서 전체에서 `find`를 모두 `with`로 바꾼다. 글자 모양은 지운 글자를 잇는다.
    /// 바꾼 수를 돌려준다.
    pub fn replace_text(&mut self, table: Option<&str>, find: &str, with: &str) -> Result<usize> {
        if find.is_empty() {
            return Ok(0);
        }
        let hits_json = self
            .core
            .search_all_text_native(find, true, true)
            .map_err(|e| Error::Fill(e.to_string()))?;
        let hits: Vec<Value> =
            serde_json::from_str(&hits_json).map_err(|e| Error::Fill(e.to_string()))?;
        let scope = match table {
            None => None,
            Some(sel) => {
                let all = self.tables();
                let i = table::find_table(&all, sel)
                    .ok_or_else(|| Error::Data(format!("표를 찾지 못했어요: \"{sel}\"")))?;
                Some((all[i].addr.section, all[i].addr.para))
            }
        };
        let picked: Vec<usize> = hits
            .iter()
            .enumerate()
            .filter(|(_, h)| match scope {
                None => true,
                Some((sec, para)) => {
                    h.get("cellContext").is_some()
                        && h["sec"].as_u64() == Some(sec as u64)
                        && h["para"].as_u64() == Some(para as u64)
                }
            })
            .map(|(i, _)| i)
            .collect();
        // 뒤에서부터 바꿔야 앞 매치 번호가 그대로다
        for &n in picked.iter().rev() {
            self.core
                .replace_nth_native(find, with, true, n)
                .map_err(|e| Error::Fill(e.to_string()))?;
        }
        Ok(picked.len())
    }

    /// `"$replace": [{"table": "자기평가서", "find": "년    월    일", "with": "2026년 12월 16일"}]`
    fn replace_json(&mut self, spec: &Value) -> Result<usize> {
        let items = spec
            .as_array()
            .ok_or_else(|| Error::Data("\"$replace\"는 배열이어야 해요".into()))?;
        let mut n = 0;
        for it in items {
            let s = |k: &str| it.get(k).and_then(Value::as_str);
            let (Some(find), Some(with)) = (s("find"), s("with")) else {
                return Err(Error::Data(
                    "\"$replace\" 항목에는 \"find\"와 \"with\" 글자가 있어야 해요".into(),
                ));
            };
            n += self.replace_text(s("table"), find, with)?;
        }
        Ok(n)
    }

    /// 서식 준비: 누름틀·셀 이름이 없는 서식(관공서 별지 서식 등)의 빈 칸에 셀 이름을 붙인다.
    /// 한 번 붙여 저장해 두면 그다음부터는 [`Template::fill_json`]으로 이름만 써서 채운다.
    ///
    /// ```json
    /// { "감리자지정 신청서": { "사업주체_상호": [4, 3], "감리원_성명": [[20, 2], [21, 2]] },
    ///   "#5": { "신용평가등급_평점": [4, 8] } }
    /// ```
    /// 바깥 키는 표를 찾는 말(그 글자가 든 첫 표, 또는 `#번호`), 안쪽은 셀 이름 → [행, 열]
    /// ([`Template::tables`]의 `row`·`col`). 붙인 이름 수를 돌려준다.
    pub fn name_cells_json(&mut self, json: &str) -> Result<usize> {
        let value: Value = serde_json::from_str(json).map_err(|e| Error::Data(e.to_string()))?;
        let obj = value
            .as_object()
            .ok_or_else(|| Error::Data("최상위는 JSON 객체여야 해요".into()))?;
        let all = self.tables();
        let mut named = 0;
        for (selector, cells) in obj {
            let i = table::find_table(&all, selector)
                .ok_or_else(|| Error::Data(format!("표를 찾지 못했어요: \"{selector}\"")))?;
            let cells = cells.as_object().ok_or_else(|| {
                Error::Data(format!("\"{selector}\": 셀 이름 → [행, 열] 객체여야 해요"))
            })?;
            for (name, pos) in cells {
                // [행, 열] 하나, 또는 [[행, 열], ...] 여러 칸(같은 이름 → 배열 값으로 차례대로 채움)
                let list: Vec<&Value> = match pos.as_array() {
                    Some(a) if a.first().is_some_and(Value::is_array) => a.iter().collect(),
                    _ => vec![pos],
                };
                for p in list {
                    let rc = p.as_array().and_then(|a| {
                        a.iter()
                            .map(|v| v.as_u64().and_then(|n| u16::try_from(n).ok()))
                            .collect::<Option<Vec<u16>>>()
                    });
                    let Some(&[row, col]) = rc.as_deref() else {
                        return Err(Error::Data(format!(
                            "\"{name}\": [행, 열] 또는 [[행, 열], ...] 이어야 해요"
                        )));
                    };
                    table::name_cell(&mut self.core, &all[i].addr, row, col, name)?;
                    named += 1;
                }
            }
        }
        Ok(named)
    }

    /// 저장한다. HWP/HWPX는 다시 열어 쪽수·텍스트가 같은지 확인한 바이트만 돌려준다.
    pub fn save(&self, format: OutputFormat) -> Result<Vec<u8>> {
        match format {
            OutputFormat::Pdf => self.save_pdf(&PdfOptions::default()),
            OutputFormat::Hwpx | OutputFormat::Hwp => {
                let bytes = if format == OutputFormat::Hwpx {
                    self.core.export_hwpx_native()
                } else {
                    self.core.export_hwp_native()
                }
                .map_err(|e| Error::Save(e.to_string()))?;
                self.verify(&bytes)?;
                Ok(bytes)
            }
        }
    }

    /// 옵션을 주어 PDF로 저장한다 (인쇄용 렌더링: 빈 누름틀 안내문은 찍히지 않음).
    ///
    /// 문서 글꼴 사슬의 한글 글꼴이 서버에 하나도 없으면, 숫자·라틴 글자가 이모지 글꼴로
    /// 찍히지 않도록 서버에 있는 글꼴을 끼워 넣어 만든다(이때 PDF 문서 개요는 빠진다).
    pub fn save_pdf(&self, options: &PdfOptions) -> Result<Vec<u8>> {
        fonts::PdfPlan::new(options).save_pdf(&self.core)
    }

    /// PDF로 저장하고, 서버에 없어 다른 글꼴로 바뀐 문서 글꼴을 보고서로 함께 돌려준다.
    ///
    /// 보고서는 PDF와 같은 SVG·같은 글꼴 폴더로 글자 배치를 한 번 더 돌려 만들므로
    /// [`Template::save_pdf`]보다 시간이 더 든다(대략 1.5~2배).
    pub fn save_pdf_with_report(&self, options: &PdfOptions) -> Result<(Vec<u8>, PdfFontReport)> {
        let report = self.pdf_font_report(options)?;
        Ok((self.save_pdf(options)?, report))
    }

    /// PDF를 만들지 않고 글꼴 보고서만 만든다 (서버 글꼴 점검용).
    pub fn pdf_font_report(&self, options: &PdfOptions) -> Result<PdfFontReport> {
        fonts::report(&self.core, options)
    }

    fn verify(&self, bytes: &[u8]) -> Result<()> {
        let reopened = DocumentCore::from_bytes(bytes).map_err(|e| Error::Verify(e.to_string()))?;
        if reopened.page_count() != self.core.page_count() {
            return Err(Error::Verify(format!(
                "쪽수 {} → {}",
                self.core.page_count(),
                reopened.page_count()
            )));
        }
        if paragraph_texts(&reopened) != paragraph_texts(&self.core) {
            return Err(Error::Verify("문단 텍스트가 저장 전과 달라요".into()));
        }
        Ok(())
    }
}

/// 값이 표 반복 행 지정이면 (행들, 옵션)을 돌려준다.
/// 값이 그림 지정(`{"image": base64, ...}`)이면 (바이트, 옵션)을 돌려준다.
fn image_spec(v: &Value) -> Result<Option<(Vec<u8>, ImageOptions)>> {
    use base64::Engine as _;
    let Some(o) = v.as_object() else {
        return Ok(None);
    };
    let Some(b64) = o.get("image") else {
        return Ok(None);
    };
    let b64 = b64
        .as_str()
        .ok_or_else(|| Error::Data("\"image\"는 base64 글자여야 해요".into()))?;
    let data = base64::engine::general_purpose::STANDARD
        .decode(b64.trim())
        .map_err(|e| Error::Data(format!("\"image\" base64: {e}")))?;
    let mut opts = o.clone();
    opts.remove("image");
    let opts: ImageOptions =
        serde_json::from_value(Value::Object(opts)).map_err(|e| Error::Data(e.to_string()))?;
    Ok(Some((data, opts)))
}

type RowsSpec = (Vec<serde_json::Map<String, Value>>, RowsOptions);

fn rows_spec(v: &Value) -> Result<Option<RowsSpec>> {
    let as_rows = |items: &Vec<Value>| -> Option<Vec<serde_json::Map<String, Value>>> {
        if items.is_empty() {
            return None;
        }
        items.iter().map(|i| i.as_object().cloned()).collect()
    };
    match v {
        Value::Array(items) => Ok(as_rows(items).map(|r| (r, RowsOptions::default()))),
        Value::Object(o) if o.contains_key("image") => Ok(None),
        Value::Object(o) => {
            let rows = o.get("rows").and_then(Value::as_array).ok_or_else(|| {
                Error::Data("표 지정 객체에는 \"rows\" 배열이 있어야 해요".into())
            })?;
            let rows: Vec<_> = rows
                .iter()
                .map(|i| i.as_object().cloned())
                .collect::<Option<_>>()
                .ok_or_else(|| Error::Data("\"rows\"의 각 항목은 객체여야 해요".into()))?;
            let mut opts = o.clone();
            opts.remove("rows");
            let opts: RowsOptions = serde_json::from_value(Value::Object(opts))
                .map_err(|e| Error::Data(e.to_string()))?;
            Ok(Some((rows, opts)))
        }
        _ => Ok(None),
    }
}

pub(crate) fn scalar_text(v: &Value) -> Result<String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Null => Ok(String::new()),
        _ => Err(Error::Data(
            "값은 글자·숫자·참거짓 또는 그 배열이어야 해요".into(),
        )),
    }
}

fn paragraph_texts(core: &DocumentCore) -> Vec<String> {
    core.document()
        .sections
        .iter()
        .flat_map(|s| s.paragraphs.iter().map(|p| p.text.clone()))
        .collect()
}

/// SDK 버전 (Cargo 패키지 버전)
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
