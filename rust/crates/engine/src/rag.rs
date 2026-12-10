//! Retrieval for one question: search the knowledge base, rerank, and keep what fits the model's
//! window. The model has about 8k tokens per request; the books get at most CONTEXT_CHARS.

use std::collections::HashSet;

use crate::kb::Chunk;

/// How many passages the knowledge base is asked for; the reranker narrows them down.
pub const SEARCH_CHUNKS: u32 = 12;
/// At most this many passages reach the model.
pub const MAX_PASSAGES: usize = 5;
/// At most this many figure passages reach the model, leaving room for text explanation.
pub const MAX_FIGURES_IN_CONTEXT: usize = 2;
/// Minimum reranker score for a figure to be promoted or shown when the student asks for a picture.
pub const FIGURE_LEAD_MIN: f64 = 0.25;
/// Minimum reranker score to surface a single figure proactively in a normal conversation.
pub const FIGURE_AUTO_MIN: f64 = 0.72;
/// Below this reranker score the best passage does not answer the question. Chat and practice
/// use the same threshold, so a topic that cannot ground an answer cannot ground a practice set.
pub const GROUNDED_MIN: f64 = 0.2;
/// About 5k tokens of book text (Indonesian runs near 3.5 characters per token).
pub const CONTEXT_CHARS: usize = 17_000;
/// One passage never takes more than this, so one long chunk cannot crowd out the rest.
pub const PASSAGE_CHARS: usize = 4_000;

/// A passage chosen for the answer, numbered as the model cites it: `[1]`, `[2]`...
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    pub number: u32,
    pub chunk: Chunk,
    pub score: f64,
}

impl Passage {
    /// The page as a reader counts it in the PDF, from 1. The knowledge base counts from 0:
    /// its page 117 of the grade 7 science book is the PDF's 118th page.
    pub fn pdf_page(&self) -> Option<u32> {
        self.chunk.page.map(|p| p + 1)
    }
}

/// What one retrieval produced. A dependency that is down must never look like a book with
/// nothing in it, so the scored-but-empty case is separate from the could-not-score case.
#[derive(Debug, Clone)]
pub enum Retrieval {
    /// Passages whose best score clears `GROUNDED_MIN`.
    Grounded(Vec<Passage>),
    /// Scored, and nothing in the books answers the question.
    Insufficient { best: Option<f64> },
    /// The search failed or relevance could not be scored; the cause is for the log.
    Unavailable(String),
}

/// Page-layout noise the PDF extraction leaves: carriage returns and runs of blank space.
pub fn clean(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(text.len());
    let mut blank = 0;
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() {
            blank += 1;
            if blank == 1 {
                out.push('\n');
            }
            continue;
        }
        blank = 0;
        out.push_str(line);
        out.push('\n');
    }
    out.trim().to_owned()
}

/// Cut at a character boundary, at most `max` characters.
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(max).collect();
    cut.push('…');
    cut
}

/// Whether a figure chunk is worth showing: excludes book covers (page 0) and full-page scans.
pub fn is_useful_figure(chunk: &Chunk) -> bool {
    if !chunk.is_figure() {
        return false;
    }
    if chunk.page == Some(0) {
        return false;
    }
    let trimmed = chunk.content.trim_start();
    !trimmed
        .get(..16)
        .is_some_and(|head| head.eq_ignore_ascii_case("[document image]"))
}

/// Remove duplicate assets and unwanted/cover figures before spending reranker time on them.
/// Keeps the first occurrence of each figure asset (which carries the strongest search rank).
pub fn dedup_candidates(chunks: Vec<Chunk>, allow_figures: bool) -> Vec<Chunk> {
    let mut seen_assets: HashSet<(String, String)> = HashSet::new();
    let mut out = Vec::with_capacity(chunks.len());
    for chunk in chunks {
        if chunk.is_figure() {
            if !allow_figures || !is_useful_figure(&chunk) {
                continue;
            }
            if let Some(asset) = chunk.asset_key.as_ref()
                && !seen_assets.insert((chunk.document_id.clone(), asset.clone()))
            {
                continue;
            }
        }
        out.push(chunk);
    }
    out
}

/// Text handed to the reranker: includes chapter path and section/caption so figures are scored
/// on their textbook caption and chapter context, not only on generic visual wording.
pub fn rerank_text(chunk: &Chunk) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(prefix) = chunk
        .contextual_prefix
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(prefix.to_owned());
    }
    if let Some(section) = chunk
        .section
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        parts.push(section.to_owned());
    }
    let body = clean(&chunk.content);
    if !body.is_empty() {
        parts.push(body);
    }
    truncate(&parts.join("\n"), PASSAGE_CHARS)
}

/// Whether the student asks to see something: then a relevant figure from the book leads.
pub fn wants_picture(question: &str) -> bool {
    let q = question.to_lowercase();
    [
        "gambar",
        "foto",
        "diagram",
        "ilustrasi",
        "skema",
        "bagan",
        "grafik",
        "peta",
        "tabel",
        "kurva",
        "visual",
        "tunjukkan",
        "perlihatkan",
        "kasih liat",
        "kasih lihat",
        "liatin",
        "lihatin",
        "bentuknya",
    ]
    .iter()
    .any(|w| q.contains(w))
}

fn strip_boilerplate(raw: &str) -> Vec<&str> {
    const STOP: &[&str] = &[
        "tunjukkan",
        "tunjukin",
        "perlihatkan",
        "kasih",
        "liat",
        "lihat",
        "liatin",
        "lihatin",
        "coba",
        "tolong",
        "dong",
        "deh",
        "sih",
        "ya",
        "yah",
        "nih",
        "ada",
        "gak",
        "ga",
        "nggak",
        "tidak",
        "nya",
        "gambar",
        "gambarnya",
        "foto",
        "fotonya",
        "ilustrasi",
        "ilustrasinya",
        "visual",
        "visualnya",
        "tentang",
        "mengenai",
        "dari",
        "bisa",
        "minta",
        "cariin",
        "carikan",
        "berikan",
        "tampilkan",
    ];
    raw.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-'))
        .filter(|w| !w.is_empty())
        .filter(|w| {
            let lower = w.to_lowercase();
            !STOP.contains(&lower.as_str())
        })
        .collect()
}

/// Strip conversational picture-request boilerplate so vector search and reranking focus on the
/// subject matter ("Tunjukkan gambar tentang hukum Newton dong" -> "hukum Newton").
/// Falls back to the trimmed input if stripping leaves fewer than 2 words.
pub fn clean_search_query(raw: &str) -> String {
    let kept = strip_boilerplate(raw);
    if kept.len() >= 2 {
        kept.join(" ")
    } else {
        raw.trim().to_owned()
    }
}

/// Meaningful topic words left after stripping filler, used to detect topic-less follow-ups like
/// "ada gambarnya?" or "contohnya dong".
fn topic_word_count(text: &str) -> usize {
    const FOLLOWUP_FILLER: &[&str] = &[
        "apa",
        "itu",
        "ini",
        "gimana",
        "bagaimana",
        "kenapa",
        "mengapa",
        "contoh",
        "contohnya",
        "lagi",
        "lain",
        "sehari",
        "hari",
        "di",
        "ke",
        "yang",
        "dalam",
        "kehidupan",
        "seperti",
        "kayak",
        "bentuknya",
    ];
    strip_boilerplate(text)
        .into_iter()
        .filter(|w| {
            let lower = w.to_lowercase();
            !FOLLOWUP_FILLER.contains(&lower.as_str())
        })
        .count()
}

/// What a figure shows, short enough for a caption: the book's own caption when it has one.
pub fn figure_caption(chunk: &Chunk) -> String {
    let raw = chunk
        .section
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&chunk.content);
    let first = raw
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default();
    // The knowledge base marks the kind of picture: "[Photo] ...", "[Diagram] ...".
    let text = match first.trim().strip_prefix('[') {
        Some(rest) => rest.split_once(']').map_or(rest, |(_, after)| after),
        None => first,
    };
    truncate(text.trim().trim_end_matches('…'), 160)
}

#[derive(Hash, PartialEq, Eq)]
enum DedupeKey {
    Figure(String, String),
    Text(String, Option<u32>),
}

/// The best passages, in score order, numbered from 1, within the character budget.
/// - Text passages deduplicate to one per `(document, page)`.
/// - Figures deduplicate by `(document, asset_key)` so two different diagrams on one page stay,
///   capped at `MAX_FIGURES_IN_CONTEXT` so text explanation keeps its room.
/// - With `picture`, the best figure leads ONLY when its score meets `FIGURE_LEAD_MIN`.
pub fn select(chunks: Vec<Chunk>, scores: &[f64], picture: bool) -> Vec<Passage> {
    let mut ranked: Vec<(Chunk, f64)> = chunks
        .into_iter()
        .zip(
            scores
                .iter()
                .copied()
                .chain(std::iter::repeat(f64::NEG_INFINITY)),
        )
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    if picture
        && let Some(at) = ranked
            .iter()
            .position(|(c, score)| is_useful_figure(c) && *score >= FIGURE_LEAD_MIN)
    {
        let figure = ranked.remove(at);
        ranked.insert(0, figure);
    }
    let mut used = 0;
    let mut figures_kept = 0;
    let mut seen: HashSet<DedupeKey> = HashSet::new();
    let mut out = Vec::new();
    for (mut chunk, score) in ranked {
        if out.len() >= MAX_PASSAGES {
            break;
        }
        let is_fig = chunk.is_figure();
        if is_fig {
            if !is_useful_figure(&chunk) || figures_kept >= MAX_FIGURES_IN_CONTEXT {
                continue;
            }
            let asset = chunk.asset_key.clone().unwrap_or_default();
            if !seen.insert(DedupeKey::Figure(chunk.document_id.clone(), asset)) {
                continue;
            }
        } else if !seen.insert(DedupeKey::Text(chunk.document_id.clone(), chunk.page)) {
            continue;
        }
        chunk.content = truncate(&clean(&chunk.content), PASSAGE_CHARS);
        let len = chunk.content.chars().count();
        if used + len > CONTEXT_CHARS && !out.is_empty() {
            continue;
        }
        used += len;
        if is_fig {
            figures_kept += 1;
        }
        out.push(Passage {
            number: out.len() as u32 + 1,
            chunk,
            score,
        });
    }
    out
}

/// The book passages as the model reads them.
pub fn context_block(passages: &[Passage]) -> String {
    passages
        .iter()
        .map(|p| {
            let page = p
                .pdf_page()
                .map(|n| format!(", halaman {n}"))
                .unwrap_or_default();
            // The model is told which passages are pictures it can show, and where text sits.
            let kind = if p.chunk.is_figure() { " [Gambar]" } else { "" };
            let place = p
                .chunk
                .contextual_prefix
                .as_deref()
                .map(|c| format!("\nBagian: {c}"))
                .unwrap_or_default();
            format!(
                "[{}]{kind} {}{page}{place}\n{}",
                p.number, p.chunk.document_title, p.chunk.content
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Which `[n]` the answer actually cites.
pub fn cited_numbers(answer: &str) -> std::collections::BTreeSet<u32> {
    let mut out = std::collections::BTreeSet::new();
    let bytes = answer.as_bytes();
    let mut i = 0;
    while let Some(rel) = answer.get(i..).and_then(|rest| rest.find('[')) {
        let start = i + rel + 1;
        let digits: String = answer
            .get(start..)
            .unwrap_or_default()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        let end = start + digits.len();
        if !digits.is_empty()
            && bytes.get(end) == Some(&b']')
            && let Ok(n) = digits.parse::<u32>()
        {
            out.insert(n);
        }
        i = start;
    }
    out
}

/// The search query for a question and its conversation history:
/// - Strips picture-request boilerplate ("Tunjukkan gambar tentang hukum Newton dong" -> "hukum Newton").
/// - For short or topic-less follow-ups ("kenapa?", "ada gambarnya?"), walks back through user
///   turns to find the most recent substantive topic instead of only checking the previous turn.
pub fn search_query(question: &str, history: &[(String, String)]) -> String {
    let cleaned = clean_search_query(question);
    let words = question.split_whitespace().count();
    let needs_context = words < 5 || topic_word_count(question) < 2;
    if needs_context {
        let anchor = history
            .iter()
            .rev()
            .filter(|(role, _)| role == "user")
            .map(|(_, content)| content.as_str())
            .find(|prev| topic_word_count(prev) >= 2)
            .or_else(|| {
                history
                    .iter()
                    .rev()
                    .find(|(role, _)| role == "user")
                    .map(|(_, content)| content.as_str())
            });
        if let Some(prev) = anchor {
            let prev_clean = clean_search_query(prev);
            if topic_word_count(question) == 0 {
                return prev_clean;
            }
            return format!("{prev_clean} {cleaned}");
        }
    }
    cleaned
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "tests")]

    use super::*;

    fn chunk(doc: &str, page: u32, text: &str) -> Chunk {
        Chunk {
            content: text.into(),
            document_id: doc.into(),
            document_title: format!("Buku {doc}"),
            section: None,
            page: Some(page),
            retrieval: None,
            chunk_type: None,
            asset_key: None,
            contextual_prefix: None,
        }
    }

    fn figure(doc: &str, page: u32, text: &str) -> Chunk {
        Chunk {
            chunk_type: Some("figure".into()),
            asset_key: Some(format!("documents/t/{doc}/assets/fig-p{page}.jpg")),
            section: Some(format!("Gambar 4.{page} {text}")),
            ..chunk(doc, page, &format!("[Photo] {text}"))
        }
    }

    #[test]
    fn a_figure_leads_when_the_student_asks_for_a_picture_and_score_is_high_enough() {
        let chunks = vec![
            chunk("a", 1, "teks hukum newton"),
            figure("a", 1, "ayunan newton"),
            chunk("b", 2, "teks lain"),
        ];
        let plain = select(chunks.clone(), &[0.9, 0.5, 0.8], false);
        assert!(!plain[0].chunk.is_figure());
        assert_eq!(
            plain.len(),
            3,
            "a figure and the text on its page both stay"
        );
        let asked = select(chunks, &[0.9, 0.5, 0.8], true);
        assert!(asked[0].chunk.is_figure());
        assert_eq!(asked[0].number, 1);
        assert!(context_block(&asked).starts_with("[1] [Gambar] Buku a"));
    }

    #[test]
    fn a_low_score_figure_is_not_promoted_ahead_of_strong_text() {
        let chunks = vec![
            chunk("a", 1, "teks hukum newton"),
            figure("a", 2, "foto unrelated"),
        ];
        let asked = select(chunks, &[0.9, 0.12], true);
        assert!(
            !asked[0].chunk.is_figure(),
            "weak figure must not jump to #1"
        );
    }

    #[test]
    fn covers_and_duplicate_figure_assets_are_filtered_before_rerank() {
        let cover = figure("a", 0, "cover buku");
        let doc_img = Chunk {
            content: "[Document image] sampul buku".into(),
            ..figure("a", 2, "sampul")
        };
        let fig1 = figure("a", 5, "sel tumbuhan");
        let fig1_dup = fig1.clone();
        let fig2_same_page = Chunk {
            asset_key: Some("documents/t/a/assets/fig-p5-2.jpg".into()),
            ..figure("a", 5, "sel hewan")
        };
        let kept = dedup_candidates(vec![cover, doc_img, fig1, fig1_dup, fig2_same_page], true);
        assert_eq!(kept.len(), 2, "cover, doc image, and dup asset are dropped");
        let selected = select(kept, &[0.9, 0.8], false);
        assert_eq!(
            selected.len(),
            2,
            "two distinct figures on the same page both survive"
        );
    }

    #[test]
    fn figures_are_capped_so_text_passages_keep_room() {
        let chunks = vec![
            figure("a", 1, "fig 1"),
            figure("a", 2, "fig 2"),
            figure("a", 3, "fig 3"),
            chunk("a", 4, "teks 1"),
            chunk("a", 5, "teks 2"),
        ];
        let picked = select(chunks, &[0.99, 0.98, 0.97, 0.8, 0.7], false);
        let fig_count = picked.iter().filter(|p| p.chunk.is_figure()).count();
        assert_eq!(fig_count, MAX_FIGURES_IN_CONTEXT);
        assert_eq!(picked.len(), 4);
    }

    #[test]
    fn rerank_text_includes_prefix_section_and_content() {
        let c = Chunk {
            contextual_prefix: Some("IPA Kelas VII > Bab 3 Suhu".into()),
            section: Some("Gambar 3.14 Sambungan rel kereta".into()),
            ..figure("a", 14, "Dua batang rel besi dengan celah")
        };
        let text = rerank_text(&c);
        assert!(text.contains("IPA Kelas VII > Bab 3 Suhu"));
        assert!(text.contains("Gambar 3.14 Sambungan rel kereta"));
        assert!(text.contains("Dua batang rel besi"));
    }

    #[test]
    fn picture_requests_and_captions_are_recognised() {
        assert!(wants_picture("Tunjukkan gambar hukum Newton dong"));
        assert!(wants_picture("Kasih liat bentuknya sel tumbuhan"));
        assert!(wants_picture("Ada grafik kecepatan terhadap waktu?"));
        assert!(!wants_picture("apa itu gaya?"));
        assert_eq!(
            figure_caption(&figure("a", 7, "Ayunan Newton")),
            "Gambar 4.7 Ayunan Newton"
        );
        let bare = Chunk {
            section: None,
            ..figure("a", 7, "Bola berwarna digantung pada rangka.")
        };
        assert_eq!(
            figure_caption(&bare),
            "Bola berwarna digantung pada rangka."
        );
    }

    #[test]
    fn boilerplate_is_cleaned_from_picture_queries() {
        assert_eq!(
            clean_search_query("Tunjukkan gambar tentang hukum Newton dong"),
            "hukum Newton"
        );
        assert_eq!(
            clean_search_query("Ada gambar sambungan rel kereta api yang diberi celah?"),
            "sambungan rel kereta api yang diberi celah"
        );
    }

    #[test]
    fn the_best_passages_are_kept_numbered_and_one_per_page() {
        let chunks = vec![
            chunk("a", 1, "satu"),
            chunk("a", 2, "dua"),
            chunk("a", 2, "dua lagi"),
            chunk("b", 9, "tiga"),
        ];
        let picked = select(chunks, &[0.1, 0.9, 0.8, 0.5], false);
        let texts: Vec<&str> = picked.iter().map(|p| p.chunk.content.as_str()).collect();
        assert_eq!(texts, ["dua", "tiga", "satu"]);
        let numbers: Vec<u32> = picked.iter().map(|p| p.number).collect();
        assert_eq!(numbers, [1, 2, 3]);
    }

    #[test]
    fn the_context_stays_within_its_budget() {
        let long = "x".repeat(PASSAGE_CHARS * 2);
        let chunks = (0..8).map(|i| chunk("a", i, &long)).collect();
        let picked = select(chunks, &[1.0; 8], false);
        let total: usize = picked.iter().map(|p| p.chunk.content.chars().count()).sum();
        assert!(total <= CONTEXT_CHARS);
        assert!(
            picked
                .iter()
                .all(|p| p.chunk.content.chars().count() <= PASSAGE_CHARS + 1)
        );
    }

    #[test]
    fn pages_are_counted_from_one_for_the_reader() {
        let p = Passage {
            number: 1,
            chunk: chunk("a", 117, "x"),
            score: 1.0,
        };
        assert_eq!(p.pdf_page(), Some(118));
    }

    #[test]
    fn extraction_noise_is_cleaned() {
        assert_eq!(clean("a \r\nb\r\n\r\n\r\n\r\nc  "), "a\nb\n\nc");
    }

    #[test]
    fn cited_numbers_are_found() {
        let cited = cited_numbers("Rel memuai [1]. Juga [3][2]. Bukan [x] atau [4");
        assert_eq!(cited.into_iter().collect::<Vec<_>>(), [1, 2, 3]);
    }

    #[test]
    fn multi_turn_follow_up_keeps_earlier_substantive_topic() {
        let history = vec![
            ("user".into(), "jelaskan hukum newton".into()),
            ("assistant".into(), "Hukum Newton ada tiga...".into()),
            ("user".into(), "contoh di kehidupan sehari-hari dong".into()),
            ("assistant".into(), "Misalnya saat naik bus...".into()),
        ];
        assert_eq!(
            search_query("ada gambarnya gak?", &history),
            "jelaskan hukum newton"
        );
        assert_eq!(
            search_query(
                "kenapa begitu?",
                &[("user".into(), "apa itu pemuaian".into())]
            ),
            "apa itu pemuaian kenapa begitu"
        );
        assert_eq!(
            search_query(
                "bagaimana cara kerja termometer raksa",
                &[("user".into(), "x".into())]
            ),
            "bagaimana cara kerja termometer raksa"
        );
    }
}
