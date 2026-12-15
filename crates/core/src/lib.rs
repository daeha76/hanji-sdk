//! openhwp-sdk-core — 서식(HWP/HWPX) + 데이터 → HWPX/HWP/PDF.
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
    /// - 숫자·참/거짓은 글자로 바꿔 넣고, `null`은 건너뛴다
    pub fn fill_json(&mut self, json: &str) -> Result<FillReport> {
        let value: Value = serde_json::from_str(json).map_err(|e| Error::Data(e.to_string()))?;
        let obj = value
            .as_object()
            .ok_or_else(|| Error::Data("최상위는 JSON 객체여야 해요".into()))?;

        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for f in self.fields() {
            *counts.entry(f.name).or_insert(0) += 1;
        }

        let mut report = FillReport::default();
        let mut given: BTreeSet<&str> = BTreeSet::new();
        for (key, v) in obj {
            let Some(&count) = counts.get(key) else {
                report.unknown_keys.push(key.clone());
                continue;
            };
            let values: Vec<String> = match v {
                Value::Null => continue,
                Value::Array(items) => items.iter().map(scalar_text).collect::<Result<_>>()?,
                other => vec![scalar_text(other)?; count],
            };
            given.insert(key.as_str());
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
            .filter(|k| !given.contains(k.as_str()))
            .cloned()
            .collect();
        Ok(report)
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
    pub fn save_pdf(&self, options: &PdfOptions) -> Result<Vec<u8>> {
        let pages: Vec<u32> = (0..self.core.page_count()).collect();
        self.core
            .render_pages_pdf_native_with_options(&pages, &options.to_rhwp())
            .map_err(|e| Error::Save(e.to_string()))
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

fn scalar_text(v: &Value) -> Result<String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Null => Ok(String::new()),
        _ => Err(Error::Data("값은 글자·숫자·참거짓 또는 그 배열이어야 해요".into())),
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
