//! PDF 글꼴 대체 보고서.
//!
//! PDF는 rhwp가 쪽마다 SVG를 만들고 usvg가 글꼴을 골라 찍는다. 서버에 문서 글꼴이 없으면
//! usvg가 다른 글꼴로 바꿔 찍는데, 엔진은 이를 알려 주지 않는다. 여기서는 PDF와 **같은 SVG·같은
//! 글꼴 데이터베이스**로 usvg 글자 배치를 한 번 더 돌려, 글자마다 실제로 고른 글꼴을 모은다.
//! 그래서 "추측"이 아니라 PDF에 실제로 들어간 글꼴을 보고한다.
//!
//! ## 이모지 글꼴 대체 고치기
//! rhwp 0.9.2의 글꼴 사슬은 `…한글 글꼴들…, 'Segoe UI Emoji','Noto Emoji','Noto Color Emoji', serif`
//! 이다. 사슬의 한글 글꼴이 서버에 하나도 없으면 usvg가 **이모지 글꼴을 기본 글꼴로** 골라
//! 숫자·라틴 글자가 컬러 이모지로 찍힌다. 그런 사슬이 있을 때만 서버에 있는 한글 글꼴(없으면
//! 숫자·라틴이 있는 일반 글꼴)을 이모지 앞에 끼워 넣은 SVG로 PDF를 만든다([`PdfPlan`]).
//! 진짜 이모지 글자는 기본 글꼴에 없으므로 여전히 글자별 대체로 이모지 글꼴에서 찍힌다.

use crate::{Error, PdfOptions, Result};
use rhwp::DocumentCore;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};
use usvg::fontdb;
use usvg::fontdb::Database;

/// 빈칸으로 찍힌 글자를 보고서에 몇 개까지 담을지
const MAX_MISSING_CHARS: usize = 50;

/// PDF 저장 때 글꼴이 어떻게 쓰였는지에 대한 보고서
#[derive(Debug, Clone, Default, Serialize)]
pub struct PdfFontReport {
    /// 문서가 요청한 글꼴별 결과 (이름 순)
    pub fonts: Vec<FontUse>,
    /// 서버에 없어 다른 글꼴로 바뀐 문서 글꼴 이름 (이름 순)
    pub missing_fonts: Vec<String>,
    /// 어느 글꼴에도 모양이 없어 빈 네모(□)로 찍힌 글자 수
    pub missing_glyphs: usize,
    /// 빈 네모로 찍힌 글자 (중복 없이 앞에서부터 최대 50개)
    pub missing_chars: String,
    /// 문서 글꼴 사슬이 서버에서 하나도 없어 SDK가 대신 끼워 넣은 글꼴
    /// (키: "serif"·"sans-serif"·"monospace"). 비어 있으면 엔진 기본 동작 그대로다.
    pub fallback_fonts: BTreeMap<String, String>,
}

impl PdfFontReport {
    /// 모든 문서 글꼴이 서버에 있고 빈 네모로 찍힌 글자도 없으면 true
    pub fn is_clean(&self) -> bool {
        self.missing_fonts.is_empty() && self.missing_glyphs == 0
    }
}

/// 문서 글꼴 하나의 사용 결과
#[derive(Debug, Clone, Default, Serialize)]
pub struct FontUse {
    /// 문서가 요청한 글꼴 이름 (예: "함초롬바탕")
    pub requested: String,
    /// 서버에 이 이름의 글꼴이 있으면 true
    pub found: bool,
    /// 이 글꼴로 요청되어 찍힌 글자 수
    pub glyphs: usize,
    /// 요청과 다른 글꼴로 찍힌 글자 수. `found`여도 그 글꼴에 없는 기호·한자는 여기에 센다.
    pub substituted_glyphs: usize,
    /// 실제로 찍은 글꼴과 글자 수 (많이 쓴 순)
    pub used: Vec<UsedFace>,
    /// 이 글꼴이 나온 쪽 번호 (1부터)
    pub pages: Vec<u32>,
}

/// 실제로 찍은 글꼴 하나
#[derive(Debug, Clone, Serialize)]
pub struct UsedFace {
    /// 글꼴 가족 이름 (서버 글꼴 파일에 적힌 이름)
    pub family: String,
    pub glyphs: usize,
}

#[derive(Default)]
struct Tally {
    glyphs: usize,
    substituted: usize,
    used: BTreeMap<String, usize>,
    pages: BTreeSet<u32>,
}

fn family_matches(face: &fontdb::FaceInfo, name: &str) -> bool {
    face.families
        .iter()
        .any(|(n, _)| n == name || n.eq_ignore_ascii_case(name))
}

fn requested_name(font: &usvg::Font) -> String {
    match font.families().first() {
        Some(usvg::FontFamily::Named(n)) => n.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

/// 문서 전체를 PDF와 같은 조건으로 배치해 글꼴 보고서를 만든다.
pub(crate) fn report(core: &DocumentCore, options: &PdfOptions) -> Result<PdfFontReport> {
    let plan = PdfPlan::new(options);
    let db = plan.db.clone();
    let mut usvg_opts = usvg::Options {
        fontdb: db.clone(),
        ..usvg::Options::default()
    };
    // PDF 변환과 같은 글자별 대체 규칙
    usvg_opts.font_resolver.select_fallback =
        rhwp::renderer::pdf::pdf_font_fallback_selector_with_limits(4_096, 262_144);

    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let mut missing_glyphs = 0usize;
    let mut missing_chars: Vec<char> = Vec::new();

    for page in 0..core.page_count() {
        let svg = core
            .render_page_svg_layer_with_profile_native(page, rhwp::paint::RenderProfile::Print)
            .map_err(|e| Error::Save(format!("{}쪽 그리기: {e}", page + 1)))?;
        let svg = rhwp::renderer::pdf::apply_pdf_font_options(&plan.patch_svg(&svg), &plan.export);
        let tree = usvg::Tree::from_str(&svg, &usvg_opts)
            .map_err(|e| Error::Save(format!("{}쪽 SVG 해석: {e}", page + 1)))?;
        let mut ctx = Walk {
            db: &db,
            page: page + 1,
            tallies: &mut tallies,
            missing_glyphs: &mut missing_glyphs,
            missing_chars: &mut missing_chars,
        };
        ctx.group(tree.root());
    }

    let mut report = PdfFontReport {
        missing_glyphs,
        missing_chars: missing_chars.into_iter().collect(),
        fallback_fonts: plan
            .insert
            .iter()
            .map(|(g, f)| (g.to_string(), f.clone()))
            .collect(),
        ..Default::default()
    };
    for (requested, t) in tallies {
        let found = db.faces().any(|f| family_matches(f, &requested));
        if !found {
            report.missing_fonts.push(requested.clone());
        }
        let mut used: Vec<UsedFace> = t
            .used
            .into_iter()
            .map(|(family, glyphs)| UsedFace { family, glyphs })
            .collect();
        used.sort_by(|a, b| b.glyphs.cmp(&a.glyphs).then(a.family.cmp(&b.family)));
        report.fonts.push(FontUse {
            requested,
            found,
            glyphs: t.glyphs,
            substituted_glyphs: t.substituted,
            used,
            pages: t.pages.into_iter().collect(),
        });
    }
    Ok(report)
}

struct Walk<'a> {
    db: &'a fontdb::Database,
    page: u32,
    tallies: &'a mut BTreeMap<String, Tally>,
    missing_glyphs: &'a mut usize,
    missing_chars: &'a mut Vec<char>,
}

impl Walk<'_> {
    fn group(&mut self, g: &usvg::Group) {
        for node in g.children() {
            match node {
                usvg::Node::Group(g) => self.group(g),
                usvg::Node::Text(t) => self.text(t),
                _ => {}
            }
        }
    }

    fn text(&mut self, text: &usvg::Text) {
        // 원래 글자 순서대로 (요청 글꼴, 글자 수) 구간을 만든다.
        let mut spans: Vec<(String, usize)> = Vec::new();
        for chunk in text.chunks() {
            let body = chunk.text();
            for span in chunk.spans() {
                let n = body
                    .get(span.start()..span.end())
                    .map_or(0, |s| s.chars().count());
                spans.push((requested_name(span.font()), n));
            }
        }
        if spans.is_empty() {
            return;
        }
        // 배치된 글자는 (왼쪽→오른쪽 글에서는) 원래 순서를 따른다. 글자 수로 구간에 나눠 준다.
        let mut idx = 0usize;
        let mut left = spans[0].1;
        for laid in text.layouted() {
            for g in &laid.positioned_glyphs {
                while left == 0 && idx + 1 < spans.len() {
                    idx += 1;
                    left = spans[idx].1;
                }
                let requested = &spans[idx].0;
                let face = self.db.face(g.font);
                let family = face
                    .and_then(|f| f.families.first())
                    .map_or_else(|| "?".to_string(), |(n, _)| n.clone());
                let same = face.is_some_and(|f| family_matches(f, requested));
                let tally = self.tallies.entry(requested.clone()).or_default();
                tally.glyphs += 1;
                tally.pages.insert(self.page);
                *tally.used.entry(family).or_insert(0) += 1;
                if !same {
                    tally.substituted += 1;
                }
                if g.id.0 == 0 && !g.text.trim().is_empty() {
                    *self.missing_glyphs += 1;
                    for c in g.text.chars() {
                        if self.missing_chars.len() < MAX_MISSING_CHARS
                            && !self.missing_chars.contains(&c)
                        {
                            self.missing_chars.push(c);
                        }
                    }
                }
                left = left.saturating_sub(g.text.chars().count().max(1));
            }
        }
    }
}

/// 이모지 글꼴 3개 (rhwp 0.9.2 글꼴 사슬 끝부분, 이 순서로 붙어 나온다)
const EMOJI_FAMILIES: [&str; 3] = ["Segoe UI Emoji", "Noto Emoji", "Noto Color Emoji"];

/// rhwp 0.9.2 `renderer::font_fallback`의 글꼴 사슬에서 이모지 앞 글꼴들 (계열별).
/// rhwp를 올릴 때 이 목록도 함께 확인한다 (Cargo.toml에서 `=0.9.2`로 고정).
const CHAIN_SERIF: &[&str] = &[
    "Haansoft Batang",
    "Batang",
    "바탕",
    "Nanum Myeongjo",
    "AppleMyungjo",
    "Noto Serif KR",
    "Noto Serif CJK KR",
    "HCR Batang",
    "함초롬바탕",
    "HCR Batang Ext",
    "함초롬바탕 확장",
    "HCR Batang ExtB",
    "함초롬바탕 확장B",
    "RHWP Old Hangul",
];
const CHAIN_SANS: &[&str] = &[
    "Malgun Gothic",
    "맑은 고딕",
    "Apple SD Gothic Neo",
    "HCR Dotum",
    "함초롬돋움",
    "Noto Sans KR ExtraLight",
    "Noto Sans KR",
    "Noto Sans CJK KR",
    "Pretendard",
    "HCR Batang",
    "함초롬바탕",
    "HCR Batang Ext",
    "함초롬바탕 확장",
    "HCR Batang ExtB",
    "함초롬바탕 확장B",
    "RHWP Old Hangul",
];
const CHAIN_MONO: &[&str] = &["GulimChe", "굴림체", "D2Coding", "Noto Sans Mono"];

/// 사슬의 글꼴이 없을 때 먼저 찾아볼 이름 (계열별, 앞일수록 우선)
const PREFER_SERIF: &[&str] = &[
    "Noto Serif CJK KR",
    "Noto Serif KR",
    "NanumMyeongjo",
    "나눔명조",
    "Nanum Myeongjo",
    "바탕",
    "Batang",
    "AppleMyungjo",
    "UnBatang",
    "은 바탕",
];
const PREFER_SANS: &[&str] = &[
    "Noto Sans CJK KR",
    "Noto Sans KR",
    "NanumGothic",
    "나눔고딕",
    "Malgun Gothic",
    "맑은 고딕",
    "Apple SD Gothic Neo",
    "UnDotum",
    "은 돋움",
];
const PREFER_MONO: &[&str] = &[
    "Noto Sans Mono CJK KR",
    "D2Coding",
    "NanumGothicCoding",
    "나눔고딕코딩",
];

/// PDF 한 번에 쓰는 글꼴 준비물: rhwp 옵션, 글꼴 DB, 이모지 앞에 끼워 넣을 글꼴
pub(crate) struct PdfPlan {
    pub(crate) export: rhwp::renderer::pdf::PdfExportOptions,
    pub(crate) db: Arc<Database>,
    /// 계열("serif"·"sans-serif"·"monospace") → 끼워 넣을 글꼴 가족 이름
    pub(crate) insert: BTreeMap<&'static str, String>,
}

impl PdfPlan {
    pub(crate) fn new(options: &PdfOptions) -> Self {
        let mut export = options.to_rhwp();
        let db = font_database(&export.font_paths);
        let mut insert = BTreeMap::new();
        for (generic, chain, prefer, user) in [
            ("serif", CHAIN_SERIF, PREFER_SERIF, &options.fallback_serif),
            (
                "sans-serif",
                CHAIN_SANS,
                PREFER_SANS,
                &options.fallback_sans,
            ),
            ("monospace", CHAIN_MONO, PREFER_MONO, &options.fallback_mono),
        ] {
            if chain.iter().any(|n| family_exists(&db, n)) {
                continue;
            }
            if let Some(family) = pick_fallback(&db, user.as_deref(), prefer) {
                insert.insert(generic, family);
            }
        }
        // 사슬 끝 일반 계열(serif 등)도 같은 글꼴을 가리키게 한다.
        if let Some(f) = insert.get("serif") {
            export.fallback_serif = f.clone();
        }
        if let Some(f) = insert.get("sans-serif") {
            export.fallback_sans = f.clone();
        }
        if let Some(f) = insert.get("monospace") {
            export.fallback_mono = f.clone();
        }
        Self { export, db, insert }
    }

    /// 이모지 글꼴 앞에 대체 글꼴을 끼워 넣는다. 끼울 글꼴이 없으면 그대로.
    pub(crate) fn patch_svg(&self, svg: &str) -> String {
        if self.insert.is_empty() {
            return svg.to_string();
        }
        let mut out = svg.to_string();
        for quote in ["&apos;", "'"] {
            let emoji: String = EMOJI_FAMILIES
                .iter()
                .map(|f| format!("{quote}{f}{quote},"))
                .collect();
            for (generic, family) in &self.insert {
                let tail = format!("{emoji}{generic}\"");
                if !out.contains(&tail) {
                    continue;
                }
                let name = xml_attr_escape(family);
                out = out.replace(&tail, &format!("{quote}{name}{quote},{tail}"));
            }
        }
        out
    }

    /// PDF 바이트. 끼울 글꼴이 없으면 rhwp 기본 경로(문서 개요 포함) 그대로 쓴다.
    pub(crate) fn save_pdf(&self, core: &DocumentCore) -> Result<Vec<u8>> {
        let pages: Vec<u32> = (0..core.page_count()).collect();
        if self.insert.is_empty() {
            return core
                .render_pages_pdf_native_with_options(&pages, &self.export)
                .map_err(|e| Error::Save(e.to_string()));
        }
        // 고친 SVG로 직접 만든다. 링크·책갈피는 그대로 넣고, 문서 개요(PDF 목차)는 빠진다.
        let profile = rhwp::paint::RenderProfile::Print;
        let mut svgs = Vec::with_capacity(pages.len());
        let mut links = Vec::with_capacity(pages.len());
        let mut dests = Vec::with_capacity(pages.len());
        for &p in &pages {
            let svg = core
                .render_page_svg_layer_with_profile_native(p, profile)
                .map_err(|e| Error::Save(e.to_string()))?;
            svgs.push(self.patch_svg(&svg));
            let tree = core
                .build_page_layer_tree_with_profile(p, profile)
                .map_err(|e| Error::Save(e.to_string()))?;
            links.push(
                core.pdf_links_in_layer_tree(&tree)
                    .map_err(|e| Error::Save(e.to_string()))?,
            );
            dests.push(
                core.bookmarks_in_layer_tree(&tree)
                    .map_err(|e| Error::Save(e.to_string()))?,
            );
        }
        rhwp::renderer::pdf::svgs_to_pdf_with_annotations(&svgs, &links, &dests, &self.export)
            .map_err(Error::Save)
    }
}

fn xml_attr_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// rhwp `create_fontdb`(비공개)와 같은 순서로 만든 글꼴 DB. 글꼴 폴더·환경변수별로 한 번만 만든다.
fn font_database(font_paths: &[std::path::PathBuf]) -> Arc<Database> {
    static CACHE: OnceLock<Mutex<BTreeMap<String, Arc<Database>>>> = OnceLock::new();
    let key = format!("{:?}|{:?}", font_paths, std::env::var_os("RHWP_FONT_PATH"));
    let cache = CACHE.get_or_init(Default::default);
    if let Some(db) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return db;
    }
    let mut db = Database::new();
    db.load_system_fonts();
    rhwp::renderer::font_paths::load_into_fontdb(&mut db, font_paths);
    let db = Arc::new(db);
    if let Ok(mut c) = cache.lock() {
        c.insert(key, db.clone());
    }
    db
}

fn family_exists(db: &Database, name: &str) -> bool {
    db.faces().any(|f| family_matches(f, name))
}

fn is_emoji_face(face: &fontdb::FaceInfo) -> bool {
    face.families.iter().any(|(n, _)| {
        let n = n.to_ascii_lowercase();
        n.contains("emoji") || n.contains("symbol")
    })
}

fn face_has_chars(db: &Database, id: fontdb::ID, chars: &[char]) -> bool {
    db.with_face_data(id, |data, index| {
        ttf_parser::Face::parse(data, index)
            .map(|f| chars.iter().all(|&c| f.glyph_index(c).is_some()))
            .unwrap_or(false)
    })
    .unwrap_or(false)
}

/// 대체 글꼴 고르기: 사용자가 준 이름 → 선호 목록 → 한글·숫자·라틴이 있는 아무 글꼴
/// → 숫자·라틴이 있는 아무 글꼴. 이모지·기호 글꼴은 고르지 않는다.
fn pick_fallback(db: &Database, user: Option<&str>, prefer: &[&str]) -> Option<String> {
    let usable = |f: &fontdb::FaceInfo, chars: &[char]| {
        !is_emoji_face(f) && f.style == fontdb::Style::Normal && face_has_chars(db, f.id, chars)
    };
    let name_of = |f: &fontdb::FaceInfo| f.families.first().map(|(n, _)| n.clone());
    for name in user.into_iter().chain(prefer.iter().copied()) {
        if db
            .faces()
            .any(|f| family_matches(f, name) && usable(f, &['0', 'A']))
        {
            return Some(name.to_string());
        }
    }
    for chars in [&['가', '0', 'A'][..], &['0', 'A'][..]] {
        if let Some(name) = db.faces().find(|f| usable(f, chars)).and_then(name_of) {
            return Some(name);
        }
    }
    None
}
