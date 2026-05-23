use facet::Facet;
use facet_search::{scalar_paths, score_value};

fn main() -> anyhow::Result<()> {
    let user = User {
        name: "Erik".to_string(),
        animals: vec![
            Animal::Dog(Dog {
                name: "Rex".to_string(),
                age: 4,
            }),
            Animal::Cat(Cat {
                name: "Mittens".to_string(),
                age: 7,
                lives_left: 9,
                allowed_outside: true,
            }),
        ],
    };

    println!("Scalar paths from shape:");
    for path in scalar_paths(User::SHAPE) {
        println!("- {path}");
    }

    let scores = score_value(&user, "rex");
    println!("\nScores:");
    for (path, score) in scores {
        println!("- {path}: {score:.3}");
    }
    Ok(())
}

#[derive(Debug, Facet)]
pub struct User {
    name: String,
    animals: Vec<Animal>,
}

#[derive(Debug, Facet)]
#[repr(C)]
pub enum Animal {
    Dog(Dog),
    Cat(Cat),
}

#[derive(Debug, Facet)]
pub struct Dog {
    name: String,
    age: u32,
}

#[derive(Debug, Facet)]
pub struct Cat {
    name: String,
    age: u32,
    lives_left: u8,
    allowed_outside: bool,
}
