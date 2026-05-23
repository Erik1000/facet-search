use std::sync::{Arc, RwLock};

use facet::Facet;
use facet_format::FormatDeserializer;
use facet_json::JsonParser;

#[derive(Debug, Facet)]
struct Address {
    city: String,
    zip: u32,
}

#[derive(Debug, Facet)]
struct Person {
    name: String,
    email: Arc<RwLock<String>>,
    tags: Vec<String>,
    address: Option<Address>,
}

#[derive(Debug, Facet)]
struct Metadata {
    category: String,
    priority: u8,
}

#[derive(Debug, Facet)]
struct Project {
    title: String,
    contributors: Vec<Arc<RwLock<Person>>>,
    keywords: Vec<Vec<String>>,
    metadata: Option<Metadata>,
}

const PEOPLE_JSON: &str = r#"
[
  {
    "name": "Ada Lovelace",
    "email": "ada@example.com",
    "tags": ["math", "poetry", "analysis"],
    "address": { "city": "London", "zip": 10001 }
  },
  {
    "name": "Alan Turing",
    "email": "alan@computing.org",
    "tags": ["cryptography", "computing", "logic"],
    "address": null
  },
  {
    "name": "Grace Hopper",
    "email": "grace@navy.mil",
    "tags": ["compiler", "navy", "rust"],
    "address": { "city": "Arlington", "zip": 22204 }
  }
]
"#;

fn parse_people() -> Vec<Person> {
    let mut parser = JsonParser::<true>::new(PEOPLE_JSON.as_bytes());
    let mut deserializer = FormatDeserializer::new_owned(&mut parser);
    deserializer.deserialize().expect("json parse failed")
}

const PROJECTS_JSON: &str = r#"
[
    {
        "title": "Analytical Engine",
        "contributors": [
            {
                "name": "Ada Lovelace",
                "email": "ada@example.com",
                "tags": ["math", "poetry", "analysis"],
                "address": { "city": "London", "zip": 10001 }
            }
        ],
        "keywords": [["engine", "analysis"], ["notes"]],
        "metadata": { "category": "history", "priority": 2 }
    },
    {
        "title": "Compiler",
        "contributors": [
            {
                "name": "Grace Hopper",
                "email": "grace@navy.mil",
                "tags": ["compiler", "navy", "rust"],
                "address": { "city": "Arlington", "zip": 22204 }
            }
        ],
        "keywords": [["compiler", "tooling"], ["navy"]],
        "metadata": { "category": "systems", "priority": 1 }
    },
    {
        "title": "Encrypted Mail",
        "contributors": [
            {
                "name": "Alan Turing",
                "email": "alan@computing.org",
                "tags": ["cryptography", "computing", "logic"],
                "address": null
            }
        ],
        "keywords": [["crypto", "mail"], ["logic"]],
        "metadata": null
    }
]
"#;

fn parse_projects() -> Vec<Project> {
    let mut parser = JsonParser::<true>::new(PROJECTS_JSON.as_bytes());
    let mut deserializer = FormatDeserializer::new_owned(&mut parser);
    deserializer.deserialize().expect("json parse failed")
}

fn best_match<'a, T>(items: &'a [T], query: &str) -> Option<(&'a T, facet_search::Score)>
where
    T: Facet<'static>,
{
    items
        .iter()
        .map(|item| {
            let scores = facet_search::score_value(item, query);
            let avg = facet_search::average_score(&scores);
            (item, avg)
        })
        .max_by(|(_, left), (_, right)| left.total_cmp(right))
}

fn best_match_selected<'a, T>(
    items: &'a [T],
    query: &str,
    targets: &[facet_path::Path],
) -> Option<(&'a T, facet_search::Score)>
where
    T: Facet<'static>,
{
    items
        .iter()
        .map(|item| {
            let scores = facet_search::score_value_selected(item, query, targets);
            let avg = facet_search::average_score(&scores);
            (item, avg)
        })
        .max_by(|(_, left), (_, right)| left.total_cmp(right))
}

#[test]
fn json_best_match_by_name() {
    let people = parse_people();
    let (best, _) = best_match(&people, "turing").expect("no results");

    assert_eq!(best.name, "Alan Turing");
}

#[test]
fn json_best_match_by_city() {
    let people = parse_people();
    let sample_scores = facet_search::score_value(&people[0], "");
    let targets: Vec<facet_path::Path> = sample_scores
        .keys()
        .filter(|path| path.format().ends_with(".city"))
        .cloned()
        .collect();
    let (best, _) = best_match_selected(&people, "london", &targets).expect("no results");

    assert_eq!(best.name, "Ada Lovelace");
}

#[test]
fn json_selected_targets_email_only() {
    let people = parse_people();
    let targets: Vec<facet_path::Path> = facet_search::scalar_paths(Person::SHAPE)
        .into_iter()
        .filter(|path| path.format() == "email")
        .collect();
    assert!(!targets.is_empty());
    for path in &targets {
        println!("{}", path.format());
    }

    let (best, score) = best_match_selected(&people, "navy", &targets).expect("no results");

    assert_eq!(best.name, "Grace Hopper");
    println!("{score}");
    assert!(score > 0.0);
}

#[test]
fn json_selected_targets_tags_only() {
    let people = parse_people();
    let sample_scores = facet_search::score_value(&people[0], "");
    let targets: Vec<facet_path::Path> = sample_scores
        .keys()
        .filter(|path| path.format().starts_with("tags"))
        .cloned()
        .collect();

    assert!(!targets.is_empty());

    let max_score = |scores: &std::collections::BTreeMap<facet_path::Path, facet_search::Score>| {
        scores.values().copied().fold(0.0, f32::max)
    };

    let ada_scores = facet_search::score_value_selected(&people[0], "rust", &targets);
    let alan_scores = facet_search::score_value_selected(&people[1], "rust", &targets);
    let grace_scores = facet_search::score_value_selected(&people[2], "rust", &targets);

    let grace_max = max_score(&grace_scores);

    assert!(grace_max > max_score(&ada_scores));
    assert!(grace_max > max_score(&alan_scores));
}

#[test]
fn json_nested_keywords_best_match() {
    let projects = parse_projects();
    let sample_scores = facet_search::score_value(&projects[0], "");
    let targets: Vec<facet_path::Path> = sample_scores
        .keys()
        .filter(|path| path.format().starts_with("keywords"))
        .cloned()
        .collect();

    assert!(!targets.is_empty());

    let max_score = |scores: &std::collections::BTreeMap<facet_path::Path, facet_search::Score>| {
        scores.values().copied().fold(0.0, f32::max)
    };

    let engine_scores = facet_search::score_value_selected(&projects[0], "compiler", &targets);
    let compiler_scores = facet_search::score_value_selected(&projects[1], "compiler", &targets);
    let mail_scores = facet_search::score_value_selected(&projects[2], "compiler", &targets);

    let compiler_max = max_score(&compiler_scores);

    assert!(compiler_max > max_score(&engine_scores));
    assert!(compiler_max > max_score(&mail_scores));
}

#[test]
fn json_metadata_optional_paths() {
    let projects = parse_projects();
    let sample_scores = facet_search::score_value(&projects[0], "");
    let targets: Vec<facet_path::Path> = sample_scores
        .keys()
        .filter(|path| {
            let formatted = path.format();
            formatted.contains("metadata") && formatted.ends_with("category")
        })
        .cloned()
        .collect();

    let (best, _) = best_match_selected(&projects, "systems", &targets).expect("no results");

    assert_eq!(best.title, "Compiler");
}

#[test]
fn json_best_match_across_contributors() {
    let projects = parse_projects();
    let (best, _) = best_match(&projects, "turing").expect("no results");

    assert_eq!(best.title, "Encrypted Mail");
}
