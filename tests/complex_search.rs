use facet::Facet;

#[derive(Debug, Facet)]
struct Address {
    city: String,
    zip: u32,
}

#[derive(Debug, Facet)]
struct Person {
    name: String,
    email: String,
    address: Address,
}

fn best_match<'a>(items: &'a [Person], query: &str) -> Option<(&'a Person, facet_search::Score)> {
    items
        .iter()
        .map(|item| {
            let scores = facet_search::score_value(item, query);
            let avg = facet_search::average_score(&scores);
            (item, avg)
        })
        .max_by(|(_, left), (_, right)| left.total_cmp(right))
}

#[test]
fn picks_best_match_by_average_score() {
    let people = vec![
        Person {
            name: "Ada Lovelace".to_string(),
            email: "ada@example.com".to_string(),
            address: Address {
                city: "London".to_string(),
                zip: 10001,
            },
        },
        Person {
            name: "Alan Turing".to_string(),
            email: "alan@computing.org".to_string(),
            address: Address {
                city: "Manchester".to_string(),
                zip: 94043,
            },
        },
        Person {
            name: "Grace Hopper".to_string(),
            email: "grace@navy.mil".to_string(),
            address: Address {
                city: "Arlington".to_string(),
                zip: 22204,
            },
        },
    ];

    let (best, score) = best_match(&people, "grace").expect("no results");

    assert!(score > 0.0);
    assert_eq!(best.name, "Grace Hopper");
}

#[test]
fn best_match_changes_with_query() {
    let people = vec![
        Person {
            name: "Ada Lovelace".to_string(),
            email: "ada@example.com".to_string(),
            address: Address {
                city: "London".to_string(),
                zip: 10001,
            },
        },
        Person {
            name: "Alan Turing".to_string(),
            email: "alan@computing.org".to_string(),
            address: Address {
                city: "Manchester".to_string(),
                zip: 94043,
            },
        },
    ];

    let (first, _) = best_match(&people, "alan").expect("no results");
    let (second, _) = best_match(&people, "ada").expect("no results");

    assert_eq!(first.name, "Alan Turing");
    assert_eq!(second.name, "Ada Lovelace");
}
