//! Every upstream JSON shape, and its conversion to and from the ports types. Nothing else in
//! this crate names an upstream field: when the real API differs, this file is the only thing that
//! changes.
//!
//! The upstream mixes naming styles where its real API does (`documentId` camelCase beside
//! `page_url` snake_case); the tests pin those exact spellings.

use std::collections::BTreeMap;

use belajar_ports::upstream::{
    Chapter, ChatEvent, ChatOutcome, ChatRequest, ChatRole, Mapel, PracticeAnswer, PracticeEvent,
    PracticeOption, PracticeProgress, PracticeQuestion, PracticeRequest, PracticeSet,
    PracticeStage, PracticeType, QuestionKind, QuestionScore, Source, UpstreamError,
};
use eventsource_stream::Event;
use serde::{Deserialize, Serialize};

use crate::streams::SseStep;

// ===== mapel =======================================================================================================

#[derive(Debug, Deserialize)]
pub(crate) struct MapelWire {
    mapel: String,
    knowledge_base_id: String,
    document_count: u32,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(crate) enum MapelResponseWire {
    Bare(Vec<MapelWire>),
    Wrapped { data: Vec<MapelWire> },
}

impl MapelResponseWire {
    pub(crate) fn into_mapel(self) -> Vec<Mapel> {
        let list = match self {
            Self::Bare(list) | Self::Wrapped { data: list } => list,
        };
        list.into_iter()
            .map(|wire| Mapel {
                name: wire.mapel,
                knowledge_base_id: wire.knowledge_base_id,
                document_count: wire.document_count,
            })
            .collect()
    }
}

// ===== chapters =====================================================================================================

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChapterWire {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    number: Option<u32>,
    title: String,
    #[serde(default)]
    document_id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChaptersResponseWire {
    #[serde(default)]
    data: Vec<ChapterWire>,
}

impl ChaptersResponseWire {
    pub(crate) fn into_chapters(self) -> Vec<Chapter> {
        self.data
            .into_iter()
            .enumerate()
            .map(|(index, wire)| {
                let seq = (index + 1) as u32;
                let id = wire
                    .id
                    .filter(|s| !s.trim().is_empty())
                    .or_else(|| {
                        let doc_prefix: String = wire
                            .document_id
                            .as_deref()
                            .unwrap_or_default()
                            .chars()
                            .filter(|c| c.is_ascii_alphanumeric())
                            .take(8)
                            .collect();
                        let num = wire.number.unwrap_or(seq);
                        (!doc_prefix.is_empty()).then(|| format!("{doc_prefix}-bab-{num}"))
                    })
                    .unwrap_or_else(|| format!("bab-{seq}"));
                Chapter {
                    id,
                    number: seq,
                    title: wire.title,
                }
            })
            .collect()
    }
}

// ===== chat request =================================================================================================

#[derive(Debug, Serialize)]
pub(crate) struct ChatBody {
    messages: Vec<MessageWire>,
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    mapel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<String>,
    sources: &'static str,
    inline_figures: bool,
}

impl ChatBody {
    pub(crate) fn from(request: &ChatRequest) -> Self {
        Self {
            messages: request
                .messages
                .iter()
                .map(|message| MessageWire {
                    role: message.role.into(),
                    content: message.content.clone(),
                })
                .collect(),
            stream: true,
            mapel: request.mapel.clone(),
            chapter: request.chapter.clone(),
            sources: "cited",
            inline_figures: true,
        }
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct MessageWire {
    role: RoleWire,
    content: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RoleWire {
    System,
    User,
    Assistant,
}

impl From<ChatRole> for RoleWire {
    fn from(role: ChatRole) -> Self {
        match role {
            ChatRole::System => RoleWire::System,
            ChatRole::User => RoleWire::User,
            ChatRole::Assistant => RoleWire::Assistant,
        }
    }
}

// ===== chat chunks ==================================================================================================

#[derive(Debug, Deserialize)]
pub(crate) struct ChatChunkWire {
    #[serde(default)]
    choices: Vec<ChoiceWire>,
    #[serde(default)]
    sources: Vec<SourceWire>,
    grounded: Option<bool>,
    retrieval_score: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ChoiceWire {
    delta: DeltaWire,
    finish_reason: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub(crate) struct DeltaWire {
    content: Option<String>,
}

// ===== sources (the upstream's own mixed-case spelling) ==============================================================

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub(crate) struct SourceWire {
    title: String,
    section: Option<String>,
    // The upstream spells this field camelCase; serde must match it exactly.
    #[allow(non_snake_case, reason = "the upstream's own field name on the wire")]
    documentId: String,
    page: Option<u32>,
    /// 1-based page number sent by Elise prod alongside 0-based `page`.
    #[serde(default)]
    display_page: Option<u32>,
    #[serde(default)]
    number: u32,
    cited: bool,
    page_url: Option<String>,
    // Absent from an upstream that returns no figures.
    #[serde(default)]
    figure_url: Option<String>,
    #[serde(default)]
    figure_caption: Option<String>,
    /// Official Kemendikdasmen BSE PDF URL (`#page=N`).
    #[serde(default)]
    bse_url: Option<String>,
    /// Official Kemendikdasmen BSE catalog page URL.
    #[serde(default)]
    bse_catalog_url: Option<String>,
}

impl SourceWire {
    fn into_source(self) -> Source {
        Source {
            number: self.number,
            title: self.title,
            section: self.section,
            document_id: self.documentId,
            // Prefer 1-based `display_page` when present (Elise's `page` is 0-based).
            page: self.display_page.or(self.page),
            cited: self.cited,
            page_url: self.page_url,
            figure_url: self.figure_url,
            figure_caption: self.figure_caption,
            bse_url: self.bse_url,
            bse_catalog_url: self.bse_catalog_url,
        }
    }
}

// ===== practice request ==============================================================================================

#[derive(Debug, Serialize)]
pub(crate) struct GenerateBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    topics: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mapel: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chapter: Option<String>,
    practice_type: &'static str,
    total_questions: u8,
    stream: bool,
}

impl GenerateBody {
    pub(crate) fn from(request: &PracticeRequest) -> Self {
        // One topic is sent as `topic`, several as `topics`; the upstream reads just one of them.
        let (topic, topics) = match request.topics.as_slice() {
            [one] => (Some(one.clone()), None),
            many => (None, Some(many.to_vec())),
        };
        Self {
            topic,
            topics,
            mapel: request.mapel.clone(),
            chapter: request.chapter.clone(),
            practice_type: practice_type_name(request.practice_type),
            total_questions: request.total_questions,
            stream: true,
        }
    }
}

fn practice_type_name(practice_type: PracticeType) -> &'static str {
    match practice_type {
        PracticeType::McqNormal => "mcq_normal",
        PracticeType::McqMultipleCorrect => "mcq_multiple_correct",
        PracticeType::McqStory => "mcq_story",
        PracticeType::McqMixed => "mcq_mixed",
    }
}

// ===== practice progress ============================================================================================

#[derive(Debug, Deserialize)]
pub(crate) struct ProgressWire {
    stage: String,
    #[serde(default)]
    delivered: u32,
    #[serde(default)]
    total: u32,
    #[serde(default)]
    elapsed_s: f64,
}

impl ProgressWire {
    fn into_progress(self) -> Option<PracticeProgress> {
        let stage = match self.stage.as_str() {
            "retrieval" => PracticeStage::Retrieval,
            "generating" => PracticeStage::Generating,
            "checking" => PracticeStage::Checking,
            "labelling" => PracticeStage::Labelling,
            // Unknown stages are ignored so new upstream pipeline stages never break the stream.
            _ => return None,
        };
        let elapsed_ms = (self.elapsed_s * 1000.0).round().max(0.0) as u64;
        Some(PracticeProgress {
            stage,
            delivered: self.delivered,
            total: self.total,
            elapsed_ms,
        })
    }
}

// ===== practice set =================================================================================================

#[derive(Debug, Deserialize)]
pub(crate) struct PracticeSetWire {
    #[serde(default)]
    questions: Vec<QuestionWire>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OptionsWire {
    Map(BTreeMap<String, String>),
    List(Vec<OptionWire>),
}

impl Default for OptionsWire {
    fn default() -> Self {
        Self::List(Vec::new())
    }
}

impl OptionsWire {
    fn into_options(self) -> Vec<PracticeOption> {
        match self {
            Self::Map(map) => map
                .into_iter()
                .map(|(label, text)| PracticeOption { label, text })
                .collect(),
            Self::List(list) => list
                .into_iter()
                .map(|option| PracticeOption {
                    label: option.label,
                    text: option.text,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum AnswerKeyWire {
    One(String),
    Many(Vec<String>),
}

impl Default for AnswerKeyWire {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl AnswerKeyWire {
    fn into_labels(self) -> Vec<String> {
        match self {
            Self::One(label) => {
                let trimmed = label.trim();
                if trimmed.is_empty() {
                    Vec::new()
                } else {
                    vec![trimmed.to_owned()]
                }
            }
            Self::Many(labels) => labels,
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct QuestionWire {
    #[serde(alias = "question_id")]
    id: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default, alias = "scenario")]
    story: Option<String>,
    question: String,
    #[serde(default)]
    options: OptionsWire,
    #[serde(default, alias = "answer_key")]
    answer: AnswerKeyWire,
    #[serde(default, alias = "pembahasan")]
    explanation: String,
    source: Option<SourceWire>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct OptionWire {
    label: String,
    text: String,
}

impl PracticeSetWire {
    fn into_set(self, raw: serde_json::Value) -> Result<PracticeSet, String> {
        let questions = self
            .questions
            .into_iter()
            .map(|wire| wire.into_question())
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PracticeSet { questions, raw })
    }
}

impl QuestionWire {
    fn into_question(self) -> Result<PracticeQuestion, String> {
        let kind = match self.kind.as_str() {
            "mcq_single" | "mcq_normal" | "mcq_story" => QuestionKind::Single,
            "mcq_multi" | "mcq_multiple_correct" => QuestionKind::Multiple,
            other => return Err(other.to_owned()),
        };
        let story = self.story.filter(|s| !s.trim().is_empty());
        Ok(PracticeQuestion {
            id: self.id,
            kind,
            story,
            stem: self.question,
            options: self.options.into_options(),
            answer: self.answer.into_labels(),
            explanation: self.explanation,
            source: self.source.map(|wire| wire.into_source()),
        })
    }
}

// ===== errors =======================================================================================================

#[derive(Debug, Deserialize)]
pub(crate) struct ErrorBodyWire {
    pub(crate) error: ErrorDetailWire,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ErrorDetailWire {
    message: String,
    code: Option<String>,
}

impl ErrorDetailWire {
    pub(crate) fn detail(self) -> String {
        match self.code {
            Some(code) => format!("{} (code: {code})", self.message),
            None => self.message,
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct StreamErrorWire {
    error: ErrorDetailWire,
    status: Option<u16>,
}

// ===== grade ========================================================================================================

#[derive(Debug, Serialize)]
pub(crate) struct GradeBody {
    practice: serde_json::Value,
    /// Elise prod expects an object map: `{"q1": "A", "q2": ["A", "C"]}`.
    answers: BTreeMap<String, GradeAnswerValue>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(crate) enum GradeAnswerValue {
    Single(String),
    Multiple(Vec<String>),
}

impl GradeBody {
    pub(crate) fn from(set: &PracticeSet, answers: &[PracticeAnswer]) -> Self {
        let map = answers
            .iter()
            .map(|answer| {
                let kind = set
                    .questions
                    .iter()
                    .find(|q| q.id == answer.question_id)
                    .map(|q| q.kind);
                let is_multi = match kind {
                    Some(QuestionKind::Multiple) => true,
                    Some(QuestionKind::Single) => false,
                    None => answer.selected.len() != 1,
                };
                let value = if is_multi {
                    GradeAnswerValue::Multiple(answer.selected.clone())
                } else {
                    GradeAnswerValue::Single(answer.selected.first().cloned().unwrap_or_default())
                };
                (answer.question_id.clone(), value)
            })
            .collect();
        Self {
            practice: set.raw.clone(),
            answers: map,
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct GradeResponseWire {
    /// Elise prod v1.4.3 returns `questions: [{ question_id, correct, ... }]`.
    #[serde(default)]
    questions: Vec<EliseQuestionScoreWire>,
    /// Legacy/fake format: `results: [{ question_id, correct, score }]`.
    #[serde(default)]
    results: Vec<QuestionScoreWire>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct EliseQuestionScoreWire {
    question_id: String,
    correct: bool,
    #[serde(default)]
    score: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct QuestionScoreWire {
    question_id: String,
    correct: bool,
    score: f64,
}

impl GradeResponseWire {
    pub(crate) fn into_scores(self) -> Vec<QuestionScore> {
        if !self.questions.is_empty() {
            return self
                .questions
                .into_iter()
                .map(|wire| QuestionScore {
                    question_id: wire.question_id,
                    correct: wire.correct,
                    score: wire.score.unwrap_or(if wire.correct { 1.0 } else { 0.0 }),
                })
                .collect();
        }
        self.results
            .into_iter()
            .map(|wire| QuestionScore {
                question_id: wire.question_id,
                correct: wire.correct,
                score: wire.score,
            })
            .collect()
    }
}

// ===== the two stream translators ====================================================================================

/// A `data:` chunk of an OpenAI-style chat stream, or the stream's `event: error`.
pub(crate) fn chat_translate(event: Event) -> SseStep<ChatEvent> {
    match event.event.as_str() {
        // Unnamed events are named "message" by the SSE parser.
        "message" => {
            let data = event.data.trim();
            if data == "[DONE]" {
                return SseStep::Emit(Vec::new());
            }
            let chunk: ChatChunkWire = match serde_json::from_str(data) {
                Ok(chunk) => chunk,
                Err(error) => {
                    return SseStep::Fail(UpstreamError::Protocol(format!(
                        "could not read a chat chunk: {error}"
                    )));
                }
            };
            let Some(choice) = chunk.choices.first() else {
                return SseStep::Emit(Vec::new());
            };
            let mut items = Vec::new();
            if let Some(content) = choice.delta.content.as_deref()
                && !content.is_empty()
            {
                items.push(ChatEvent::Delta(content.to_owned()));
            }
            if choice.finish_reason.as_deref() == Some("stop") {
                let outcome = ChatOutcome {
                    sources: chunk
                        .sources
                        .into_iter()
                        .map(|wire| wire.into_source())
                        .collect(),
                    grounded: chunk.grounded.unwrap_or(false),
                    retrieval_score: chunk.retrieval_score,
                };
                // The final chunk may still carry a piece of text before its outcome.
                items.push(ChatEvent::Done(outcome));
                return SseStep::Finish(items);
            }
            SseStep::Emit(items)
        }
        "error" => failed_step(event.data.trim()),
        _ => SseStep::Emit(Vec::new()),
    }
}

/// A practice stream's `progress`, `result` or `error` event.
pub(crate) fn practice_translate(event: Event) -> SseStep<PracticeEvent> {
    let data = event.data.trim();
    match event.event.as_str() {
        "progress" => match serde_json::from_str::<ProgressWire>(data) {
            Ok(wire) => match wire.into_progress() {
                Some(progress) => SseStep::Emit(vec![PracticeEvent::Progress(progress)]),
                None => SseStep::Emit(Vec::new()),
            },
            Err(error) => SseStep::Fail(UpstreamError::Protocol(format!(
                "could not read a progress event: {error}"
            ))),
        },
        "result" => {
            let raw = match serde_json::from_str::<serde_json::Value>(data) {
                Ok(raw) => raw,
                Err(error) => {
                    return SseStep::Fail(UpstreamError::Protocol(format!(
                        "could not read the practice result: {error}"
                    )));
                }
            };
            // The whole object is kept as `raw` for grading, so read the questions from it once.
            let wire = match serde_json::from_value::<PracticeSetWire>(raw.clone()) {
                Ok(wire) => wire,
                Err(error) => {
                    return SseStep::Fail(UpstreamError::Protocol(format!(
                        "could not read the practice questions: {error}"
                    )));
                }
            };
            match wire.into_set(raw) {
                Ok(set) => SseStep::Finish(vec![PracticeEvent::Result(set)]),
                Err(unknown) => SseStep::Fail(UpstreamError::Protocol(format!(
                    "unknown question type: {unknown}"
                ))),
            }
        }
        "error" => failed_step(data),
        // Unnamed events are not part of the practice protocol; pings never reach a translate fn.
        _ => SseStep::Emit(Vec::new()),
    }
}

fn failed_step<T>(data: &str) -> SseStep<T> {
    match serde_json::from_str::<StreamErrorWire>(data) {
        Ok(wire) => SseStep::Fail(UpstreamError::Failed {
            status: wire.status.unwrap_or(502),
            detail: wire.error.detail(),
        }),
        Err(error) => SseStep::Fail(UpstreamError::Protocol(format!(
            "could not read the stream's error event: {error}"
        ))),
    }
}

#[cfg(test)]
#[path = "wire_tests.rs"]
mod tests;
