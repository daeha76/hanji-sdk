//! PDF 글꼴 대체 보고서.
//!
//! PDF는 rhwp가 쪽마다 SVG를 만들고 usvg가 글꼴을 골라 찍는다. 서버에 문서 글꼴이 없으면
//! usvg가 다른 글꼴로 바꿔 찍는데, 엔진은 이를 알려 주지 않는다. 여기서는 PDF와 **같은 SVG·같은
//! 글꼴 데이터베이스**로 usvg 글자 배치를 한 번 더 돌려, 글자마다 실제로 고른 글꼴을 모은다.
//! 그래서 "추측"이 아니라 PDF에 실제로 들어간 글꼴을 보고한다.

use crate::{Error, PdfOptions, Result};
use rhwp::DocumentCore;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use usvg::fontdb;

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

/// rhwp `create_fontdb`(비공개)와 같은 순서로 글꼴 데이터베이스를 만든다.
fn font_database(options: &rhwp::renderer::pdf::PdfExportOptions) -> fontdb::Database {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    rhwp::renderer::font_paths::load_into_fontdb(&mut db, &options.font_paths);
    db.set_serif_family(options.fallback_serif.as_str());
    db.set_sans_serif_family(options.fallback_sans.as_str());
    db.set_monospace_family(options.fallback_mono.as_str());
    db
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
    let export = options.to_rhwp();
    let db = Arc::new(font_database(&export));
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
        let svg = rhwp::renderer::pdf::apply_pdf_font_options(&svg, &export);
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
