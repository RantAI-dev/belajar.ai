//! Our eight subjects: the id the API and the web app use, the name we show, and the name the
//! upstream calls it ("mapel"). Order is the order every list shows them in.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subject {
    pub id: &'static str,
    pub name: &'static str,
    /// The upstream's `mapel` value, sent back on chat and practice requests.
    pub mapel: &'static str,
}

pub const SUBJECTS: [Subject; 8] = [
    Subject {
        id: "ipa",
        name: "IPA",
        mapel: "IPA",
    },
    Subject {
        id: "mtk",
        name: "Matematika",
        mapel: "Matematika",
    },
    Subject {
        id: "bing",
        name: "Bahasa Inggris",
        mapel: "Bahasa Inggris",
    },
    Subject {
        id: "bind",
        name: "Bahasa Indonesia",
        mapel: "Bahasa Indonesia",
    },
    Subject {
        id: "ips",
        name: "IPS",
        mapel: "IPS",
    },
    Subject {
        id: "inf",
        name: "Informatika",
        mapel: "Informatika",
    },
    Subject {
        id: "pp",
        name: "Pendidikan Pancasila",
        mapel: "Pendidikan Pancasila",
    },
    Subject {
        id: "pai",
        name: "Pendidikan Agama Islam",
        mapel: "Pendidikan Agama Islam",
    },
];

#[must_use]
pub fn by_id(id: &str) -> Option<&'static Subject> {
    SUBJECTS.iter().find(|s| s.id == id)
}

/// Matches the upstream's name ignoring case and surrounding space.
#[must_use]
pub fn by_mapel(mapel: &str) -> Option<&'static Subject> {
    let wanted = mapel.trim();
    SUBJECTS
        .iter()
        .find(|s| s.mapel.eq_ignore_ascii_case(wanted))
}

/// Deterministic subject id for any upstream `mapel` name: curated SMP subjects keep their short
/// canonical ids (`ipa`, `mtk`, ...), while SD/SMA/SMK subjects get a clean URL slug
/// (`"Bahasa Jepang"` -> `"bahasa-jepang"`, `"IPAS"` -> `"ipas"`).
#[must_use]
pub fn id_for_mapel(mapel: &str) -> String {
    if let Some(known) = by_mapel(mapel) {
        return known.id.to_owned();
    }
    let mut slug = String::with_capacity(mapel.len().min(64));
    let mut last_dash = true;
    for ch in mapel.chars() {
        if slug.len() >= 64 {
            break;
        }
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "mapel".to_owned()
    } else {
        slug
    }
}

/// Whether `id` is a syntactically valid subject id (either one of the curated 8 or a dynamic slug).
#[must_use]
pub fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Human-readable display name for a subject id, using the curated name when known and
/// title-casing dynamic slugs otherwise.
#[must_use]
pub fn display_name(id: &str) -> String {
    if let Some(known) = by_id(id) {
        return known.name.to_owned();
    }
    id.split('-')
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            "ipa" | "ips" | "ipas" | "pai" | "ppkn" | "pjok" | "pkk" | "tik" => {
                part.to_ascii_uppercase()
            }
            _ => {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => {
                        let mut word = first.to_uppercase().to_string();
                        word.push_str(chars.as_str());
                        word
                    }
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_lookups_round_trip() {
        for s in &SUBJECTS {
            assert_eq!(by_id(s.id), Some(s));
            assert_eq!(by_mapel(s.mapel), Some(s));
            assert_eq!(id_for_mapel(s.mapel), s.id);
            assert!(is_valid_id(s.id));
        }
        let mut ids: Vec<&str> = SUBJECTS.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SUBJECTS.len());
    }

    #[test]
    fn unknown_values_have_no_curated_subject_but_slugify_deterministically() {
        assert_eq!(by_id("kimia"), None);
        assert_eq!(by_mapel("Kimia"), None);
        assert_eq!(by_mapel(" ipa "), by_id("ipa"));

        assert_eq!(id_for_mapel("Fisika"), "fisika");
        assert_eq!(id_for_mapel("IPAS"), "ipas");
        assert_eq!(id_for_mapel("Bahasa Jepang"), "bahasa-jepang");
        assert_eq!(
            id_for_mapel("Matematika Tingkat Lanjut"),
            "matematika-tingkat-lanjut"
        );
        assert_eq!(display_name("ipa"), "IPA");
        assert_eq!(display_name("ipas"), "IPAS");
        assert_eq!(display_name("bahasa-jepang"), "Bahasa Jepang");

        assert!(is_valid_id("bahasa-jepang"));
        assert!(!is_valid_id(""));
        assert!(!is_valid_id("Bahasa"));
        assert!(!is_valid_id("-fisika"));
        assert!(!is_valid_id("a--b"));
    }
}
