use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use facet::Facet;
use facet_maybe_mut::MaybeMut;
use facet_reflect::Peek;

#[derive(Debug, Facet)]
struct Profile {
    age: u32,
    active: bool,
}

#[derive(Debug, Facet)]
struct User {
    name: String,
    profile: Profile,
}

fn score_for(
    scores: &std::collections::BTreeMap<facet_path::Path, facet_search::Score>,
    key: &str,
) -> facet_search::Score {
    scores
        .iter()
        .find_map(|(path, score)| {
            if path.format() == key {
                Some(*score)
            } else {
                None
            }
        })
        .unwrap_or(0.0)
}

#[test]
fn scalar_paths_collects_leaf_fields() {
    let paths = facet_search::scalar_paths(User::SHAPE);
    let formatted: Vec<String> = paths.iter().map(|path| path.format()).collect();

    assert_eq!(formatted.len(), 3);
    assert!(formatted.contains(&"name".to_string()));
    assert!(formatted.contains(&"profile.age".to_string()));
    assert!(formatted.contains(&"profile.active".to_string()));
}

#[test]
fn score_value_prefers_matching_fields() {
    let user = User {
        name: "Erik".to_string(),
        profile: Profile {
            age: 42,
            active: false,
        },
    };

    let scores = facet_search::score_value(&user, "erik");
    let name_score = score_for(&scores, "name");
    let age_score = score_for(&scores, "profile.age");

    assert!(name_score > age_score);
    assert_eq!(name_score, 1.0);
}

#[test]
fn score_selected_targets_only() {
    let user = User {
        name: "Ada".to_string(),
        profile: Profile {
            age: 12,
            active: true,
        },
    };

    let targets: Vec<facet_path::Path> = facet_search::scalar_paths(User::SHAPE)
        .into_iter()
        .filter(|path| path.format() == "name")
        .collect();

    let scores = facet_search::score_value_selected(&user, "ada", &targets);

    assert_eq!(scores.len(), 1);
    assert_eq!(score_for(&scores, "name"), 1.0);
}

#[test]
fn average_score_uses_total_divided_by_count() {
    let paths = facet_search::scalar_paths(User::SHAPE);
    let mut scores: BTreeMap<facet_path::Path, facet_search::Score> = BTreeMap::new();
    scores.insert(paths[0].clone(), 0.25);
    scores.insert(paths[1].clone(), 0.75);

    let average = facet_search::average_score(&scores);

    assert!((average - 0.5).abs() < 0.0001);
}

#[test]
fn score_maybe_mut_reads_through_lock() {
    let user = Arc::new(RwLock::new(User {
        name: "Ada".to_string(),
        profile: Profile {
            age: 7,
            active: true,
        },
    }));

    let maybe = MaybeMut::Not(Peek::new(&user));
    let scores = facet_search::score_maybe_mut(maybe, "true").expect("read lock failed");

    let active_score = score_for(&scores, "profile.active");
    let name_score = score_for(&scores, "name");

    assert!(active_score > name_score);
}
