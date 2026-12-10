//! `POST /api/v1/chat/completions`: one question, answered from the books, streamed.

use axum::Extension;
use axum::Json;
use axum::extract::State;
use axum::response::Response;
use futures::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::rag::{self, Passage};
use crate::{AppState, Figures, Grade, data_frame, error_frame, prompt, sse_channel};

/// Below this reranker score the best passage does not answer the question: say so instead of
/// letting the model stretch it.
pub const GROUNDED_MIN: f64 = 0.2;
/// Passages under this score are dropped even when a better one grounds the answer.
const PASSAGE_MIN: f64 = 0.05;
/// About 400 words: a school answer, not an essay.
const ANSWER_TOKENS: u32 = 700;

#[derive(Deserialize)]
pub(crate) struct ChatIn {
    #[serde(default)]
    messages: Vec<MessageIn>,
    #[serde(default)]
    mapel: Option<String>,
    #[serde(default)]
    #[allow(dead_code, reason = "accepted for Elise v1.15 wire parity")]
    chapter: Option<String>,
    #[serde(default)]
    #[allow(dead_code, reason = "accepted for Elise v1.15 wire parity")]
    inline_figures: Option<bool>,
}

#[derive(Deserialize, Clone)]
pub(crate) struct MessageIn {
    role: String,
    #[serde(default)]
    content: String,
}

/// belajar's system profile, the earlier turns and the new question, apart.
fn split(messages: &[MessageIn]) -> (Option<String>, Vec<(String, String)>, String) {
    let profile = messages
        .iter()
        .find(|m| m.role == "system")
        .map(|m| m.content.clone());
    let turns: Vec<&MessageIn> = messages.iter().filter(|m| m.role != "system").collect();
    let (question, earlier) = match turns.split_last() {
        Some((last, earlier)) if last.role == "user" => (last.content.clone(), earlier.to_vec()),
        _ => (String::new(), turns),
    };
    let history = earlier
        .into_iter()
        .map(|m| (m.role.clone(), m.content.clone()))
        .collect();
    (profile, history, question)
}

fn chunk_frame(content: &str) -> bytes::Bytes {
    data_frame(&json!({
        "id": "pilot-chat",
        "object": "chat.completion.chunk",
        "choices": [{ "index": 0, "delta": { "content": content }, "finish_reason": null }],
    }))
}

fn final_frame(sources: Value, grounded: bool, score: Option<f64>) -> bytes::Bytes {
    data_frame(&json!({
        "id": "pilot-chat",
        "object": "chat.completion.chunk",
        "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }],
        "sources": sources,
        "grounded": grounded,
        "retrieval_score": score,
    }))
}

/// The sources as the upstream spells them, `cited` set from the answer's own `[n]`.
/// - When the student explicitly asked for a picture, the leading relevant figure (`>= FIGURE_LEAD_MIN`)
///   counts as cited even if the model forgot its number.
/// - In normal conversation, if no figure was cited yet, a high-confidence figure (`>= FIGURE_AUTO_MIN`)
///   is surfaced automatically so helpful diagrams still appear mid-conversation.
/// - Low-confidence figures (`< FIGURE_LEAD_MIN`) never emit `figure_url`, preventing off-topic pictures.
pub(crate) fn sources_json(
    state: &AppState,
    passages: &[Passage],
    answer: &str,
    asked_picture: bool,
) -> Value {
    let mut cited = rag::cited_numbers(answer);
    if asked_picture
        && let Some(first) = passages
            .first()
            .filter(|p| rag::is_useful_figure(&p.chunk) && p.score >= rag::FIGURE_LEAD_MIN)
    {
        cited.insert(first.number);
    } else if !passages
        .iter()
        .any(|p| cited.contains(&p.number) && rag::is_useful_figure(&p.chunk))
        && let Some(best_fig) = passages
            .iter()
            .filter(|p| rag::is_useful_figure(&p.chunk) && p.score >= rag::FIGURE_AUTO_MIN)
            .max_by(|a, b| a.score.total_cmp(&b.score))
    {
        cited.insert(best_fig.number);
    }
    Value::Array(
        passages
            .iter()
            .map(|p| {
                let show_figure =
                    rag::is_useful_figure(&p.chunk) && p.score >= rag::FIGURE_LEAD_MIN;
                json!({
                    "title": p.chunk.document_title,
                    "section": p.chunk.section,
                    "documentId": p.chunk.document_id,
                    "page": p.pdf_page(),
                    "display_page": p.pdf_page(),
                    "number": p.number,
                    "cited": cited.contains(&p.number),
                    "page_url": state.page_url(&p.chunk.document_id, p.pdf_page()),
                    "figure_url": p.chunk.asset_key.as_deref().filter(|_| show_figure)
                        .map(|key| state.figure_url(&p.chunk.document_id, key)),
                    "figure_caption": show_figure.then(|| rag::figure_caption(&p.chunk)),
                })
            })
            .collect(),
    )
}

pub(crate) async fn chat(
    State(state): State<AppState>,
    Extension(Grade(grade)): Extension<Grade>,
    Json(request): Json<ChatIn>,
) -> Response {
    let (tx, response) = sse_channel();
    tokio::spawn(async move {
        let (profile, history, question) = split(&request.messages);
        let query = rag::search_query(&question, &history);
        let asked_picture = rag::wants_picture(&question);
        let started = std::time::Instant::now();
        let passages = match state
            .retrieve(
                grade,
                request.mapel.as_deref(),
                &query,
                if asked_picture {
                    Figures::Lead
                } else {
                    Figures::Allow
                },
            )
            .await
        {
            Ok(passages) => passages,
            Err(error) => {
                tracing::error!(%error, "retrieval failed");
                let _ = tx
                    .send(error_frame("the books could not be searched"))
                    .await;
                return;
            }
        };
        // Grounding checks the strongest passage overall, not passages[0], because picture-lead
        // ordering can place a relevant figure ahead of a higher-scoring text passage.
        let best = passages.iter().map(|p| p.score).reduce(f64::max);
        let passages: Vec<Passage> = passages
            .into_iter()
            .filter(|p| p.score >= PASSAGE_MIN)
            .collect();
        tracing::info!(
            grade,
            mapel = request.mapel.as_deref().unwrap_or("-"),
            passages = passages.len(),
            best = best.unwrap_or(f64::NAN),
            retrieval_ms = started.elapsed().as_millis() as u64,
            "retrieved"
        );
        if best.is_none_or(|b| b < GROUNDED_MIN) || passages.is_empty() {
            let _ = tx.send(chunk_frame(prompt::NOT_IN_BOOK)).await;
            let _ = tx.send(final_frame(json!([]), false, best)).await;
            let _ = tx
                .send(bytes::Bytes::from_static(b"data: [DONE]\n\n"))
                .await;
            return;
        }
        let history = prompt::recent_history(&history);
        let messages = prompt::answer_messages(profile.as_deref(), &history, &question, &passages);
        let mut stream = match state.llm.stream(&messages, ANSWER_TOKENS).await {
            Ok(stream) => Box::pin(stream),
            Err(error) => {
                tracing::error!(%error, "the model did not start");
                let _ = tx.send(error_frame("the model is unavailable")).await;
                return;
            }
        };
        let mut answer = String::new();
        while let Some(piece) = stream.next().await {
            match piece {
                Ok(text) => {
                    answer.push_str(&text);
                    if tx.send(chunk_frame(&text)).await.is_err() {
                        return; // belajar hung up; stop spending the model's time
                    }
                }
                Err(error) => {
                    tracing::error!(%error, "the model stream broke");
                    let _ = tx.send(error_frame("the answer was interrupted")).await;
                    return;
                }
            }
        }
        tracing::info!(
            total_ms = started.elapsed().as_millis() as u64,
            chars = answer.len(),
            "answered"
        );
        let sources = sources_json(&state, &passages, &answer, asked_picture);
        let _ = tx.send(final_frame(sources, true, best)).await;
        let _ = tx
            .send(bytes::Bytes::from_static(b"data: [DONE]\n\n"))
            .await;
    });
    response
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing, reason = "tests")]
    #![allow(clippy::expect_used, reason = "tests")]

    use super::*;

    fn m(role: &str, content: &str) -> MessageIn {
        MessageIn {
            role: role.into(),
            content: content.into(),
        }
    }

    #[test]
    fn the_profile_history_and_question_are_split() {
        let (profile, history, question) = split(&[
            m("system", "profil"),
            m("user", "apa itu kalor?"),
            m("assistant", "kalor adalah ..."),
            m("user", "contohnya?"),
        ]);
        assert_eq!(profile.as_deref(), Some("profil"));
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].0, "user");
        assert_eq!(question, "contohnya?");
    }

    fn test_state() -> AppState {
        let cfg = crate::config::Config {
            addr: "127.0.0.1:0".into(),
            public_url: "http://127.0.0.1:18095".into(),
            kb_url: "http://127.0.0.1:1".into(),
            kb_key: "k".into(),
            llm_url: "http://127.0.0.1:2".into(),
            llm_model: "base".into(),
            rerank_url: None,
            client_keys: std::collections::HashMap::new(),
            cache_dir: std::path::PathBuf::from("/tmp/pilot-test-cache"),
            timeout: std::time::Duration::from_secs(5),
        };
        std::sync::Arc::new(crate::App::new(cfg).expect("test app"))
    }

    fn fig_passage(number: u32, score: f64) -> Passage {
        Passage {
            number,
            score,
            chunk: crate::kb::Chunk {
                content: "[Diagram] Struktur sel tumbuhan".into(),
                document_id: "doc1".into(),
                document_title: "IPA Kelas VII".into(),
                section: Some("Gambar 1.2 Sel Tumbuhan".into()),
                page: Some(31),
                retrieval: None,
                chunk_type: Some("figure".into()),
                asset_key: Some("documents/ugm/doc1/assets/fig-p31-1.jpg".into()),
                contextual_prefix: None,
            },
        }
    }

    #[test]
    fn high_score_figure_surfaces_proactively_in_normal_chat() {
        let state = test_state();
        let passages = vec![
            Passage {
                number: 1,
                score: 0.95,
                chunk: crate::kb::Chunk {
                    content: "Sel tumbuhan memiliki dinding sel.".into(),
                    document_id: "doc1".into(),
                    document_title: "IPA Kelas VII".into(),
                    section: None,
                    page: Some(31),
                    retrieval: None,
                    chunk_type: Some("text".into()),
                    asset_key: None,
                    contextual_prefix: None,
                },
            },
            fig_passage(2, 0.88),
        ];
        // Model only cited [1], not [2], and student did not say "gambar".
        let out = sources_json(
            &state,
            &passages,
            "Sel tumbuhan punya dinding sel [1].",
            false,
        );
        let arr = out.as_array().expect("array");
        assert_eq!(arr[1]["cited"], Value::Bool(true));
        assert!(arr[1]["figure_url"].as_str().is_some());
    }

    #[test]
    fn low_score_figure_is_suppressed_even_when_picture_requested() {
        let state = test_state();
        let passages = vec![fig_passage(1, 0.12)];
        let out = sources_json(&state, &passages, "Ini penjelasannya [1].", true);
        let arr = out.as_array().expect("array");
        assert!(arr[0]["figure_url"].is_null());
        assert!(arr[0]["figure_caption"].is_null());
    }
}
