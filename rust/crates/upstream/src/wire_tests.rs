#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "tests"
)]

use belajar_core::grade::Grade;
use belajar_ports::upstream::{
    Assistant, ChatMessage, ChatRequest, PracticeRequest, PracticeType, QuestionKind,
};
use eventsource_stream::Event;

use super::*;

fn event(name: &str, data: &str) -> Event {
    Event {
        event: name.to_owned(),
        data: data.to_owned(),
        id: String::new(),
        retry: None,
    }
}

fn chat_request(mapel: Option<&str>, chapter: Option<&str>) -> ChatRequest {
    ChatRequest {
        grade: Grade::new(7).unwrap(),
        assistant: Assistant::Ask,
        messages: vec![
            ChatMessage {
                role: ChatRole::System,
                content: "Siswa kelas 7.".into(),
            },
            ChatMessage {
                role: ChatRole::User,
                content: "Kenapa rel diberi celah?".into(),
            },
        ],
        mapel: mapel.map(str::to_owned),
        chapter: chapter.map(str::to_owned),
    }
}

#[test]
fn delta_chunks_yield_text_and_the_final_chunk_yields_the_outcome() {
    let first = chat_translate(event(
        "message",
        r#"{"id":"c1","object":"chat.completion.chunk","choices":[{"index":0,"delta":{"content":"Rel memuai"},"finish_reason":null}]}"#,
    ));
    let SseStep::Emit(items) = first else {
        panic!("a delta chunk does not finish the stream");
    };
    assert_eq!(items, vec![ChatEvent::Delta("Rel memuai".into())]);

    // The final chunk may carry one last piece of text beside its outcome.
    let last = chat_translate(event(
        "message",
        r#"{"id":"c1","object":"chat.completion.chunk","choices":[{"index":0,"delta":{"content":" saat panas."},"finish_reason":"stop"}],"sources":[],"grounded":true,"retrieval_score":0.5}"#,
    ));
    let SseStep::Finish(items) = last else {
        panic!("the final chunk finishes the stream");
    };
    assert_eq!(items.len(), 2);
    assert_eq!(items[0], ChatEvent::Delta(" saat panas.".into()));
    let ChatEvent::Done(outcome) = &items[1] else {
        panic!("the last item is the outcome");
    };
    assert!(outcome.grounded);
    assert_eq!(outcome.retrieval_score, Some(0.5));
    assert!(outcome.sources.is_empty());
}

#[test]
fn the_final_chunk_carries_the_upstreams_mixed_case_source_fields_and_bse_links() {
    let step = chat_translate(event(
        "message",
        r#"{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}],"sources":[{"title":"IPA Kelas VII","section":"Bab 5","documentId":"kb-ipa-7","page":77,"display_page":78,"number":1,"cited":true,"page_url":"http://u/pages/kb-ipa-7/78.svg?sig=t","bse_url":"https://static.buku.kemdikbud.go.id/ipa7.pdf#page=78","bse_catalog_url":"https://buku.kemdikbud.go.id/katalog/ipa-7"},{"title":"IPA Kelas VII","section":"Bab 5","documentId":"kb-ipa-7","page":81,"number":2,"cited":false,"page_url":null}],"grounded":true,"retrieval_score":null}"#,
    ));
    let SseStep::Finish(items) = step else {
        panic!("the final chunk finishes the stream");
    };
    let ChatEvent::Done(outcome) = &items[0] else {
        panic!("the last item is the outcome");
    };
    assert_eq!(outcome.retrieval_score, None);
    let first = &outcome.sources[0];
    assert_eq!(
        (
            first.number,
            first.title.as_str(),
            first.document_id.as_str()
        ),
        (1, "IPA Kelas VII", "kb-ipa-7")
    );
    assert_eq!(first.section.as_deref(), Some("Bab 5"));
    assert_eq!(
        first.page,
        Some(78),
        "1-based display_page wins over 0-based page"
    );
    assert!(first.cited);
    assert_eq!(
        first.page_url.as_deref(),
        Some("http://u/pages/kb-ipa-7/78.svg?sig=t")
    );
    assert_eq!(
        first.bse_url.as_deref(),
        Some("https://static.buku.kemdikbud.go.id/ipa7.pdf#page=78")
    );
    assert_eq!(
        first.bse_catalog_url.as_deref(),
        Some("https://buku.kemdikbud.go.id/katalog/ipa-7")
    );
    assert!(!outcome.sources[1].cited);
    assert_eq!(outcome.sources[1].page, Some(81));
    assert_eq!(outcome.sources[1].page_url, None);
}

#[test]
fn a_figure_source_carries_its_url_and_caption() {
    let step = chat_translate(event(
        "message",
        r#"{"choices":[{"index":0,"delta":{},"finish_reason":"stop"}],"sources":[{"title":"IPA Kelas VII","section":null,"documentId":"kb-ipa-7","page":144,"number":1,"cited":true,"page_url":null,"figure_url":"http://u/assets/kb-ipa-7/fig-144.jpg","figure_caption":"Ayunan Newton"}],"grounded":true,"retrieval_score":null}"#,
    ));
    let SseStep::Finish(items) = step else {
        panic!("the final chunk finishes the stream");
    };
    let ChatEvent::Done(outcome) = &items[0] else {
        panic!("the last item is the outcome");
    };
    let figure = &outcome.sources[0];
    assert_eq!(
        figure.figure_url.as_deref(),
        Some("http://u/assets/kb-ipa-7/fig-144.jpg")
    );
    assert_eq!(figure.figure_caption.as_deref(), Some("Ayunan Newton"));
}

#[test]
fn the_done_marker_and_unnamed_noise_are_skipped() {
    assert!(matches!(
        chat_translate(event("message", "[DONE]")),
        SseStep::Emit(items) if items.is_empty()
    ));
    assert!(matches!(
        chat_translate(event("info", "{}")),
        SseStep::Emit(items) if items.is_empty()
    ));
}

#[test]
fn a_chunk_we_cannot_parse_is_a_protocol_error() {
    assert!(matches!(
        chat_translate(event("message", "not json")),
        SseStep::Fail(UpstreamError::Protocol(_))
    ));
}

#[test]
fn an_error_event_maps_to_failed_with_its_own_status() {
    let data =
        r#"{"error":{"message":"quota habis","type":"fake","code":"rate_limited"},"status":429}"#;
    let SseStep::Fail(error) = chat_translate(event("error", data)) else {
        panic!("an error event fails the stream");
    };
    let UpstreamError::Failed { status, detail } = error else {
        panic!("an error event maps to Failed: {error:?}")
    };
    assert_eq!(status, 429);
    assert_eq!(detail, "quota habis (code: rate_limited)");

    let SseStep::Fail(error) = chat_translate(event("error", r#"{"error":{"message":"boom"}}"#))
    else {
        panic!("an error event fails the stream");
    };
    assert!(matches!(error, UpstreamError::Failed { status: 502, .. }));
}

#[test]
fn mapel_accepts_a_bare_array_and_a_data_wrapped_one() {
    let bare: MapelResponseWire =
        serde_json::from_str(r#"[{"mapel":"IPA","knowledge_base_id":"kb","document_count":3}]"#)
            .unwrap();
    assert_eq!(bare.into_mapel()[0].name, "IPA");
    let wrapped: MapelResponseWire = serde_json::from_str(
        r#"{"data":[{"mapel":"IPA","knowledge_base_id":"kb","document_count":3}]}"#,
    )
    .unwrap();
    assert_eq!(wrapped.into_mapel()[0].document_count, 3);
}

#[test]
fn the_chat_body_serializes_roles_mapel_chapter_sources_and_inline_figures() {
    let body = serde_json::to_value(ChatBody::from(&chat_request(
        Some("IPA"),
        Some("doc1-bab-5"),
    )))
    .unwrap();
    assert_eq!(
        body["messages"],
        serde_json::json!([
            {"role": "system", "content": "Siswa kelas 7."},
            {"role": "user", "content": "Kenapa rel diberi celah?"}
        ])
    );
    assert_eq!(body["stream"], serde_json::json!(true));
    assert_eq!(body["mapel"], serde_json::json!("IPA"));
    assert_eq!(body["chapter"], serde_json::json!("doc1-bab-5"));
    assert_eq!(body["sources"], serde_json::json!("cited"));
    assert_eq!(body["inline_figures"], serde_json::json!(true));

    let without = serde_json::to_value(ChatBody::from(&chat_request(None, None))).unwrap();
    assert!(without.get("mapel").is_none());
    assert!(without.get("chapter").is_none());
}

fn practice_request(topics: Vec<&str>, chapter: Option<&str>) -> PracticeRequest {
    PracticeRequest {
        grade: Grade::new(7).unwrap(),
        topics: topics.into_iter().map(str::to_owned).collect(),
        mapel: None,
        chapter: chapter.map(str::to_owned),
        practice_type: PracticeType::McqNormal,
        total_questions: 5,
    }
}

#[test]
fn the_generate_body_sends_topic_for_one_topics_for_several_and_optional_chapter() {
    let one = serde_json::to_value(GenerateBody::from(&practice_request(
        vec!["Pemuaian"],
        Some("bab-5"),
    )))
    .unwrap();
    assert_eq!(one["topic"], serde_json::json!("Pemuaian"));
    assert_eq!(one["chapter"], serde_json::json!("bab-5"));
    assert!(one.get("topics").is_none());

    let several = serde_json::to_value(GenerateBody::from(&practice_request(
        vec!["Pemuaian", "Kalor"],
        None,
    )))
    .unwrap();
    assert_eq!(several["topics"], serde_json::json!(["Pemuaian", "Kalor"]));
    assert!(several.get("topic").is_none());
    assert!(several.get("chapter").is_none());
    assert_eq!(several["practice_type"], serde_json::json!("mcq_normal"));
    assert_eq!(several["total_questions"], serde_json::json!(5));
    assert_eq!(several["stream"], serde_json::json!(true));
}

#[test]
fn progress_events_convert_elapsed_to_ms_and_ignore_unknown_stages() {
    let wire: ProgressWire = serde_json::from_str(
        r#"{"stage":"generating","delivered":2,"total":5,"adapter_calls":7,"elapsed_s":1.5}"#,
    )
    .unwrap();
    assert_eq!(
        wire.into_progress().unwrap(),
        PracticeProgress {
            stage: PracticeStage::Generating,
            delivered: 2,
            total: 5,
            elapsed_ms: 1500,
        }
    );
    // An unknown stage from a newer Elise pipeline must be ignored, not kill the stream.
    let step = practice_translate(event(
        "progress",
        r#"{"stage":"planning","delivered":0,"total":5,"elapsed_s":0.1}"#,
    ));
    assert!(matches!(step, SseStep::Emit(items) if items.is_empty()));
}

const LEGACY_RESULT: &str = r#"{"practice_id":"fake-1","practice_type":"mcq_normal","mapel":"IPA","topic":"Pemuaian","questions":[{"id":"q1","type":"mcq_normal","story":null,"question":"Alat untuk mengukur suhu adalah ...","options":[{"label":"A","text":"Termometer"},{"label":"B","text":"Barometer"}],"answer":["A"],"explanation":"Suhu diukur dengan termometer.","source":{"title":"IPA VII","section":"Bab 5","documentId":"kb-ipa-7","page":70,"number":1,"cited":true,"page_url":"http://u/p.svg"}}]}"#;

const ELISE_RESULT: &str = r#"{"practice_id":"elise-1","practice_type":"mcq_story","mapel":"IPA","topic":"Pemuaian","questions":[{"question_id":"q1","type":"mcq_single","scenario":"Pak Rani menjemur besi di teras.","question":"Perubahan yang terjadi adalah ...","options":{"B":"Pengembunan","A":"Pemuaian"},"answer_key":"A","pembahasan":"Besi memuai saat dipanaskan.","source":{"title":"IPA VII","section":"Bab 5","documentId":"kb-ipa-7","page":69,"display_page":70,"number":1,"cited":true,"page_url":"http://u/p.svg"}},{"question_id":"q2","type":"mcq_multi","scenario":"Siti mengamati dua kejadian pemuaian.","question":"Manakah pernyataan yang benar?","options":{"A":"Rel diberi celah","B":"Es mencair","C":"Kaca jendela diberi ruang","D":"Air membeku"},"answer_key":["A","C"],"pembahasan":"Rel dan kaca jendela memanfaatkan celah pemuaian."}]}"#;

#[test]
fn the_result_event_parses_both_elise_prod_and_legacy_shapes() {
    let SseStep::Finish(items) = practice_translate(event("result", ELISE_RESULT)) else {
        panic!("the result event finishes the stream");
    };
    let PracticeEvent::Result(set) = &items[0] else {
        panic!("the result item is a set");
    };
    assert_eq!(set.questions.len(), 2);

    let q1 = &set.questions[0];
    assert_eq!(q1.id, "q1");
    assert_eq!(q1.kind, QuestionKind::Single);
    assert_eq!(
        q1.story.as_deref(),
        Some("Pak Rani menjemur besi di teras.")
    );
    assert_eq!(q1.options[0].label, "A");
    assert_eq!(q1.options[0].text, "Pemuaian");
    assert_eq!(q1.options[1].label, "B");
    assert_eq!(q1.answer, vec!["A".to_owned()]);
    assert_eq!(q1.explanation, "Besi memuai saat dipanaskan.");
    assert_eq!(q1.source.as_ref().unwrap().page, Some(70));

    // Story + multi-answer (`cerita_multi` in Elise v1.15.13).
    let q2 = &set.questions[1];
    assert_eq!(q2.id, "q2");
    assert_eq!(q2.kind, QuestionKind::Multiple);
    assert_eq!(
        q2.story.as_deref(),
        Some("Siti mengamati dua kejadian pemuaian.")
    );
    assert_eq!(q2.answer, vec!["A".to_owned(), "C".to_owned()]);

    // Legacy shape still works for older tests / fakes.
    let SseStep::Finish(legacy) = practice_translate(event("result", LEGACY_RESULT)) else {
        panic!("legacy result parses");
    };
    let PracticeEvent::Result(legacy_set) = &legacy[0] else {
        panic!("legacy result item");
    };
    assert_eq!(legacy_set.questions[0].id, "q1");
    assert_eq!(legacy_set.questions[0].kind, QuestionKind::Single);
}

#[test]
fn an_unknown_question_type_is_a_protocol_error() {
    let broken = LEGACY_RESULT.replace("mcq_normal", "mcq_esai");
    assert!(matches!(
        practice_translate(event("result", &broken)),
        SseStep::Fail(UpstreamError::Protocol(_))
    ));
}

#[test]
fn the_grade_body_sends_elise_answer_map() {
    let SseStep::Finish(items) = practice_translate(event("result", ELISE_RESULT)) else {
        panic!("parse elise set");
    };
    let PracticeEvent::Result(set) = &items[0] else {
        panic!("result set");
    };
    let body = serde_json::to_value(GradeBody::from(
        set,
        &[
            PracticeAnswer {
                question_id: "q1".into(),
                selected: vec!["A".into()],
            },
            PracticeAnswer {
                question_id: "q2".into(),
                selected: vec!["A".into(), "C".into()],
            },
        ],
    ))
    .unwrap();
    assert_eq!(body["practice"], set.raw);
    assert_eq!(
        body["answers"],
        serde_json::json!({
            "q1": "A",
            "q2": ["A", "C"]
        })
    );
}

#[test]
fn grade_response_accepts_both_elise_questions_and_legacy_results() {
    let elise: GradeResponseWire = serde_json::from_str(
        r#"{"questions":[{"question_id":"q1","materi":"Pemuaian","correct":true,"answered":true,"your_answer":"A","answer_key":"A","pembahasan":"Benar"},{"question_id":"q2","materi":"Pemuaian","correct":false,"answered":true,"your_answer":["A"],"answer_key":["A","C"],"pembahasan":"Kurang C"}],"score":50,"materi":[],"recommendations":[]}"#,
    )
    .unwrap();
    assert_eq!(
        elise.into_scores(),
        vec![
            QuestionScore {
                question_id: "q1".into(),
                correct: true,
                score: 1.0,
            },
            QuestionScore {
                question_id: "q2".into(),
                correct: false,
                score: 0.0,
            },
        ]
    );

    let legacy: GradeResponseWire = serde_json::from_str(
        r#"{"results":[{"question_id":"q1","correct":true,"score":1.0}],"score":1.0}"#,
    )
    .unwrap();
    assert_eq!(
        legacy.into_scores(),
        vec![QuestionScore {
            question_id: "q1".into(),
            correct: true,
            score: 1.0,
        }]
    );
}

#[test]
fn chapters_response_uses_stable_ids_and_sequential_numbers() {
    let wire: ChaptersResponseWire = serde_json::from_str(
        r#"{"object":"list","mapel":"IPA","data":[
            {"id":"4073f6d0-bab-1","number":1,"title":"Fisika — Vektor","documentId":"4073f6d0-47bf"},
            {"number":2,"title":"Biologi — Menjelajah Sel","documentId":"45de0e47-a409"},
            {"title":"Bab Umum"}
        ]}"#,
    )
    .unwrap();
    let chapters = wire.into_chapters();
    assert_eq!(
        chapters,
        vec![
            Chapter {
                id: "4073f6d0-bab-1".into(),
                number: 1,
                title: "Fisika — Vektor".into(),
            },
            Chapter {
                id: "45de0e47-bab-2".into(),
                number: 2,
                title: "Biologi — Menjelajah Sel".into(),
            },
            Chapter {
                id: "bab-3".into(),
                number: 3,
                title: "Bab Umum".into(),
            },
        ]
    );
}
