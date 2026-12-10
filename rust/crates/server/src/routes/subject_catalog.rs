//! Resolves a grade's available subjects ("mapel") from the upstream, keeping the 8 curated SMP
//! subjects in their canonical order and ids while also exposing any dynamic SD/SMA/SMK subjects
//! (e.g. IPAS, Fisika, Kimia, Biologi, Ekonomi, Bahasa Jepang) returned by `GET /api/v1/mapel`.

use std::collections::HashSet;

use belajar_core::grade::Grade;
use belajar_core::subject;
use belajar_ports::Upstream;
use belajar_ports::upstream::{Mapel, UpstreamError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResolvedSubject {
    pub id: String,
    pub name: String,
    pub mapel: String,
    pub document_count: u32,
}

/// Maps an upstream `mapel` list into our subject entries: curated subjects first in canonical
/// order, followed by any dynamic grade-specific subjects with deterministic slug ids.
pub(crate) fn from_mapel(mapel: &[Mapel]) -> Vec<ResolvedSubject> {
    let mut out = Vec::with_capacity(mapel.len());
    let mut seen: HashSet<String> = HashSet::new();

    for curated in &subject::SUBJECTS {
        if let Some(entry) = mapel
            .iter()
            .find(|entry| subject::by_mapel(&entry.name) == Some(curated))
            && seen.insert(curated.id.to_owned())
        {
            out.push(ResolvedSubject {
                id: curated.id.to_owned(),
                name: curated.name.to_owned(),
                mapel: entry.name.clone(),
                document_count: entry.document_count,
            });
        }
    }

    for entry in mapel {
        let id = subject::id_for_mapel(&entry.name);
        if seen.insert(id.clone()) {
            out.push(ResolvedSubject {
                id,
                name: entry.name.trim().to_owned(),
                mapel: entry.name.clone(),
                document_count: entry.document_count,
            });
        }
    }

    out
}

/// Lists every subject available for `grade` according to the upstream.
pub(crate) async fn list_for_grade(
    upstream: &dyn Upstream,
    grade: Grade,
) -> Result<Vec<ResolvedSubject>, UpstreamError> {
    let mapel = upstream.mapel(grade).await?;
    Ok(from_mapel(&mapel))
}

/// Looks up one subject id for `grade`. Curated SMP ids resolve without an upstream round-trip so
/// routes that only need validation still behave predictably when a grade has no upstream key;
/// dynamic SD/SMA/SMK ids are verified against `upstream.mapel(grade)`.
pub(crate) async fn resolve_subject(
    upstream: &dyn Upstream,
    grade: Grade,
    subject_id: &str,
) -> Result<Option<ResolvedSubject>, UpstreamError> {
    if let Some(curated) = subject::by_id(subject_id) {
        return Ok(Some(ResolvedSubject {
            id: curated.id.to_owned(),
            name: curated.name.to_owned(),
            mapel: curated.mapel.to_owned(),
            document_count: 0,
        }));
    }
    if !subject::is_valid_id(subject_id) {
        return Ok(None);
    }
    let subjects = list_for_grade(upstream, grade).await?;
    Ok(subjects.into_iter().find(|s| s.id == subject_id))
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, reason = "tests")]
mod tests {
    use super::*;

    fn mapel(name: &str, docs: u32) -> Mapel {
        Mapel {
            name: name.to_owned(),
            knowledge_base_id: format!("kb-{name}"),
            document_count: docs,
        }
    }

    #[test]
    fn curated_subjects_keep_canonical_order_and_dynamic_subjects_follow() {
        let resolved = from_mapel(&[
            mapel("Fisika", 3),
            mapel("Matematika", 4),
            mapel("Bahasa Jepang", 2),
            mapel("IPA", 5),
            mapel("IPAS", 6),
        ]);
        let ids: Vec<&str> = resolved.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, vec!["ipa", "mtk", "fisika", "bahasa-jepang", "ipas"]);
        assert_eq!(resolved[2].name, "Fisika");
        assert_eq!(resolved[2].mapel, "Fisika");
        assert_eq!(resolved[3].name, "Bahasa Jepang");
    }
}
