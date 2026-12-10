//! `GET /api/v1/mapel/chapters?mapel=...`: real book chapters from `rantai-kb`'s
//! `/v1/documents/{id}/structure` outlines, cleaned, deduplicated, and cached per `(grade, mapel)`.

use std::collections::BTreeMap;

use axum::Extension;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::kb::{KbChapter, KbDocument};
use crate::{AppState, Grade, error_response};

#[derive(Debug, Deserialize)]
pub(crate) struct ChaptersQuery {
    mapel: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChapterOut {
    /// Stable id built from the document id prefix and chapter number, e.g. `4073f6d0-bab-1`.
    pub id: String,
    pub number: u32,
    pub title: String,
    /// 1-based PDF page where the chapter starts.
    pub page: u32,
    pub document_id: String,
    pub document_title: String,
    pub topics: Vec<ChapterTopicOut>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChapterTopicOut {
    pub title: String,
    pub page: Option<u32>,
}

const CHAPTER_PREFIXES: &[&str] = &["bab", "tema", "unit", "chapter", "bagian", "modul"];

const NOISE_PHRASES: &[&str] = &[
    "tujuan pembelajaran",
    "peta konsep",
    "sampul bab",
    "daftar isi",
    "pengantar bab",
    "refleksi",
    "uji kompetensi",
    "aktivitas",
    "fitur-fitur",
];

fn parse_chapter_num(token: &str) -> Option<u32> {
    let clean = token
        .trim()
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    if let Ok(n) = clean.parse::<u32>()
        && (1..=30).contains(&n)
    {
        return Some(n);
    }
    match clean.as_str() {
        "i" => Some(1),
        "ii" => Some(2),
        "iii" => Some(3),
        "iv" => Some(4),
        "v" => Some(5),
        "vi" => Some(6),
        "vii" => Some(7),
        "viii" => Some(8),
        "ix" => Some(9),
        "x" => Some(10),
        "xi" => Some(11),
        "xii" => Some(12),
        "xiii" => Some(13),
        "xiv" => Some(14),
        "xv" => Some(15),
        _ => None,
    }
}

/// If `raw` starts with `<Bab|Tema|Unit|Chapter|Bagian|Modul> <num>`, returns `(num, rest)`.
fn split_chapter_heading(raw: &str) -> Option<(u32, &str)> {
    let trimmed = raw.trim();
    let mut parts = trimmed.split_whitespace();
    let first = parts.next()?.to_lowercase();
    if !CHAPTER_PREFIXES.contains(&first.as_str()) {
        return None;
    }
    let second = parts.next()?;
    let num = parse_chapter_num(second)?;
    // Find where the remainder starts after the second token.
    let after_first = trimmed
        .get(first.len()..)
        .map(str::trim_start)
        .unwrap_or_default();
    let rest = after_first
        .get(second.len()..)
        .map(str::trim_start)
        .unwrap_or_default();
    Some((num, rest))
}

fn title_case_if_all_caps(text: &str) -> String {
    let alpha: usize = text.chars().filter(|c| c.is_alphabetic()).count();
    let upper: usize = text.chars().filter(|c| c.is_uppercase()).count();
    if alpha <= 5 || upper * 100 < alpha * 85 {
        return text.to_owned();
    }
    const SMALL: &[&str] = &[
        "dan", "di", "ke", "dari", "yang", "dalam", "pada", "untuk", "atau", "dengan", "terhadap",
        "sebagai", "serta", "oleh",
    ];
    text.split_whitespace()
        .enumerate()
        .map(|(idx, word)| {
            let lower = word.to_lowercase();
            if lower == "swt." || lower == "swt" {
                return if lower.ends_with('.') {
                    "SWT.".to_owned()
                } else {
                    "SWT".to_owned()
                };
            }
            if lower == "al-qur’an" || lower == "al-qur'an" {
                return "Al-Qur’an".to_owned();
            }
            if lower == "m)" {
                return "M)".to_owned();
            }
            if idx > 0 && SMALL.contains(&lower.as_str()) {
                return lower;
            }
            let mut chars = lower.chars();
            match chars.next() {
                Some(first) => {
                    let mut out = first.to_uppercase().to_string();
                    out.push_str(chars.as_str());
                    out
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Clean PDF ligatures, leading punctuation, trailing page numbers, and ALL-CAPS headings.
fn clean_title(rest: &str) -> String {
    let normalized = rest
        .replace('˫', "fl")
        .replace("Klasiikasi", "Klasifikasi")
        .replace("klasiikasi", "klasifikasi");
    let collapsed = normalized.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed
        .trim_start_matches(['-', ':', '|', '.', '—', '–'])
        .trim();
    // Drop a trailing bare 1-3 digit page number from TOC/running headers (e.g. "Vektor 3").
    let without_page = match trimmed.rsplit_once(' ') {
        Some((head, tail))
            if (1..=3).contains(&tail.len()) && tail.chars().all(|c| c.is_ascii_digit()) =>
        {
            head.trim()
        }
        _ => trimmed,
    };
    let clean = without_page.trim_end_matches(['—', '–', '-', ':']).trim();
    title_case_if_all_caps(clean)
}

fn is_teacher_book(title: &str) -> bool {
    let lower = title.to_lowercase();
    lower.contains("buku guru") || lower.contains("panduan guru")
}

/// Prefer Edisi Revisi / single-volume Kurikulum Merdeka books over older semester-split PDFs.
fn book_priority(title: &str) -> i32 {
    let lower = title.to_lowercase();
    let mut score = 0;
    if lower.contains("edisi revisi") {
        score += 4;
    }
    if lower.contains("untuk smp") || lower.contains("untuk sma") || lower.contains("untuk sd") {
        score += 2;
    }
    if lower.contains("semester") {
        score -= 2;
    }
    score
}

/// Extract clean, deduplicated chapters from one document's outline.
pub(crate) fn extract_chapters(
    doc: &KbDocument,
    raw: &[KbChapter],
    prefix: Option<&str>,
) -> Vec<ChapterOut> {
    let mut by_num: BTreeMap<u32, ChapterOut> = BTreeMap::new();
    let id_prefix: String = doc.id.chars().take(8).collect();
    for item in raw {
        let lower = item.title.to_lowercase();
        if NOISE_PHRASES.iter().any(|p| lower.contains(p)) {
            continue;
        }
        let Some((heading_num, rest)) = split_chapter_heading(&item.title) else {
            continue;
        };
        let num = item
            .number
            .as_deref()
            .and_then(parse_chapter_num)
            .unwrap_or(heading_num);
        let title = clean_title(rest);
        let len = title.chars().count();
        if !(3..=120).contains(&len) {
            continue;
        }
        let full_title = match prefix {
            Some(sub) => format!("{sub} — {title}"),
            None => title,
        };
        let entry = by_num.get_mut(&num);
        match entry {
            None => {
                by_num.insert(
                    num,
                    ChapterOut {
                        id: format!("{id_prefix}-bab-{num}"),
                        number: num,
                        title: full_title,
                        page: item.page + 1,
                        document_id: doc.id.clone(),
                        document_title: doc.title.clone(),
                        topics: Vec::new(),
                    },
                );
            }
            Some(existing) => {
                // Keep a fuller title if the first seen occurrence was a clipped running header.
                if full_title.chars().count() > existing.title.chars().count()
                    && existing.title.chars().count() < 24
                {
                    existing.title = full_title;
                }
            }
        }
    }
    by_num.into_values().collect()
}

/// Fetch and cache real chapters for `(grade, mapel)` from `rantai-kb`'s structure outlines.
pub(crate) async fn chapters_for(
    state: &AppState,
    grade: u8,
    mapel: &str,
) -> Result<Vec<ChapterOut>, String> {
    let cache_key = (grade, mapel.trim().to_lowercase());
    {
        let cache = state.chapters_cache.read().await;
        if let Some(hit) = cache.get(&cache_key) {
            return Ok(hit.clone());
        }
    }

    let catalog = state.catalog().await?;
    let bases = catalog.bases_for(grade, Some(mapel));
    if bases.is_empty() {
        return Ok(Vec::new());
    }
    let multi_subject = bases.len() > 1;
    let mut all_chapters: Vec<ChapterOut> = Vec::new();

    for kb_id in &bases {
        let mut docs = state
            .kb
            .documents_in_bases(std::slice::from_ref(kb_id))
            .await
            .map_err(|e| e.to_string())?;
        docs.retain(|d| !is_teacher_book(&d.title));
        docs.sort_by_key(|a| std::cmp::Reverse(book_priority(&a.title)));

        let sub_prefix = if multi_subject {
            catalog
                .kb_subject(kb_id)
                .filter(|s| !s.eq_ignore_ascii_case(mapel))
        } else {
            None
        };

        let mut kb_chapters: Vec<ChapterOut> = Vec::new();
        for doc in &docs {
            let Ok(structure) = state.kb.structure(&doc.id).await else {
                continue;
            };
            let extracted = extract_chapters(doc, &structure.chapters, sub_prefix);
            if extracted.len() >= 3 {
                kb_chapters = extracted;
                break;
            }
            kb_chapters.extend(extracted);
        }
        all_chapters.extend(kb_chapters);
    }

    // Re-number sequentially across combined multi-subject books while keeping stable IDs.
    for (idx, chapter) in all_chapters.iter_mut().enumerate() {
        chapter.number = (idx + 1) as u32;
    }

    if !all_chapters.is_empty() {
        let mut cache = state.chapters_cache.write().await;
        cache.insert(cache_key, all_chapters.clone());
    }
    Ok(all_chapters)
}

pub(crate) async fn list(
    State(state): State<AppState>,
    Extension(Grade(grade)): Extension<Grade>,
    Query(query): Query<ChaptersQuery>,
) -> Response {
    let mapel = query.mapel.trim();
    if mapel.is_empty() {
        return error_response(
            StatusCode::BAD_REQUEST,
            "mapel query parameter is required",
            "invalid_request",
        );
    }
    match chapters_for(&state, grade, mapel).await {
        Ok(data) => Json(json!({
            "object": "list",
            "mapel": mapel,
            "data": data,
        }))
        .into_response(),
        Err(error) => {
            tracing::error!(%error, grade, mapel, "cannot load chapters from knowledge base");
            error_response(
                StatusCode::BAD_GATEWAY,
                "the knowledge base is unavailable",
                "kb_unavailable",
            )
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "tests")]

    use super::*;

    fn doc(id: &str, title: &str) -> KbDocument {
        KbDocument {
            id: id.into(),
            title: title.into(),
            knowledge_base_ids: Vec::new(),
        }
    }

    fn ch(number: Option<&str>, title: &str, page: u32) -> KbChapter {
        KbChapter {
            number: number.map(str::to_owned),
            title: title.into(),
            page,
        }
    }

    #[test]
    fn noisy_running_headers_and_toc_items_collapse_into_clean_chapters() {
        let d = doc(
            "4073f6d0-47bf-4547-95b2-2a53dabd5e99",
            "Fisika untuk SMAMA Kelas XI",
        );
        let raw = vec![
            ch(Some("1"), "1. Sampul Bab/Cover", 4),
            ch(Some("1"), "BAB 1 Tujuan Pembelajaran", 4),
            ch(None, "Kelas VII IPA BS Sem 2_MJCrev2017", 0),
            ch(Some("1"), "Bab 1 | Vektor 3", 24),
            ch(Some("1"), "Bab 1 | Vektor 5", 26),
            ch(Some("2"), "Bab 2 | Kinematika 29", 50),
            ch(
                Some("III"),
                "BAB III UANG, IN˫ASI, DAN KEBIJAKAN MONETER",
                100,
            ),
        ];
        let out = extract_chapters(&d, &raw, Some("Fisika"));
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].id, "4073f6d0-bab-1");
        assert_eq!(out[0].title, "Fisika — Vektor");
        assert_eq!(out[0].page, 25);
        assert_eq!(out[1].title, "Fisika — Kinematika");
        assert_eq!(
            out[2].title,
            "Fisika — Uang, Inflasi, dan Kebijakan Moneter"
        );
    }

    #[test]
    fn roman_and_arabic_headings_are_cleaned_and_sorted() {
        let d = doc(
            "abcdef12-0000-0000-0000-000000000000",
            "IPA Kelas VII Edisi Revisi",
        );
        let raw = vec![
            ch(
                Some("V"),
                "Bab V Karakteristik dan Klasiikasi Makhluk Hidup",
                150,
            ),
            ch(Some("I"), "Bab I Hakikat Ilmu Sains dan Metode Ilmiah", 16),
            ch(Some("II"), "Tema II Keberagaman Lingkungan Sekitar —", 76),
        ];
        let out = extract_chapters(&d, &raw, None);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].title, "Hakikat Ilmu Sains dan Metode Ilmiah");
        assert_eq!(out[1].title, "Keberagaman Lingkungan Sekitar");
        assert_eq!(out[2].title, "Karakteristik dan Klasifikasi Makhluk Hidup");
    }
}
