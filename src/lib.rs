#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};

use facet::{Def, Facet, Shape};
use facet_maybe_mut::{MakeLockError, MaybeMut};
use facet_path::walk::{self, ShapeVisitor, VisitDecision};
use facet_path::{Path, PathStep};
use facet_reflect::Peek;

pub type Score = f32;

#[derive(Debug, Default)]
pub struct ScalarPathFinder {
    pub paths: Vec<Path>,
}

impl ShapeVisitor for ScalarPathFinder {
    fn enter(&mut self, path: &Path, shape: &'static Shape) -> VisitDecision {
        if matches!(shape.def, Def::Scalar) {
            self.paths.push(path.clone());
        }
        VisitDecision::Recurse
    }
}

/// Collect scalar leaf paths from a type's `Shape`.
pub fn scalar_paths(shape: &'static Shape) -> Vec<Path> {
    let mut finder = ScalarPathFinder::default();
    let _ = walk::walk_shape(shape, &mut finder);
    finder.paths
}

/// Score scalar leaf values from a `&T` using a string query.
pub fn score_value<'mem, 'facet, T>(value: &'mem T, query: &str) -> BTreeMap<Path, Score>
where
    T: Facet<'facet> + ?Sized,
{
    score_peek(Peek::new(value), query)
}

/// Score scalar leaf values from a `Peek` using a string query.
pub fn score_peek<'mem, 'facet>(peek: Peek<'mem, 'facet>, query: &str) -> BTreeMap<Path, Score> {
    let query = normalize_query(query);
    let mut scores = BTreeMap::new();
    let mut path = Path::new(peek.shape());
    walk_peek(peek, &mut path, &query, &mut scores);
    scores
}

/// Score scalar leaf values for only the selected target paths.
pub fn score_peek_selected<'mem, 'facet>(
    peek: Peek<'mem, 'facet>,
    query: &str,
    targets: &[Path],
) -> BTreeMap<Path, Score> {
    let query = normalize_query(query);
    let target_steps: BTreeSet<Vec<PathStep>> =
        targets.iter().map(|target| target.steps.clone()).collect();
    let mut scores = BTreeMap::new();
    let mut path = Path::new(peek.shape());
    walk_peek_selected(peek, &mut path, &query, &target_steps, &mut scores);
    scores
}

/// Score scalar leaf values from a `MaybeMut`, acquiring a read lock when needed.
pub fn score_maybe_mut<'mem, 'facet>(
    value: MaybeMut<'mem, 'facet>,
    query: &str,
) -> Result<BTreeMap<Path, Score>, MakeLockError<'mem, 'facet>> {
    let guard = value.read()?;
    Ok(score_peek(guard.as_peek(), query))
}

/// Score scalar leaf values for only the selected target paths from a `&T`.
pub fn score_value_selected<'mem, 'facet, T>(
    value: &'mem T,
    query: &str,
    targets: &[Path],
) -> BTreeMap<Path, Score>
where
    T: Facet<'facet> + ?Sized,
{
    score_peek_selected(Peek::new(value), query, targets)
}

/// Score scalar leaf values for only the selected target paths from a `MaybeMut`.
pub fn score_maybe_mut_selected<'mem, 'facet>(
    value: MaybeMut<'mem, 'facet>,
    query: &str,
    targets: &[Path],
) -> Result<BTreeMap<Path, Score>, MakeLockError<'mem, 'facet>> {
    let guard = value.read()?;
    Ok(score_peek_selected(guard.as_peek(), query, targets))
}

/// Compute the average score as total score divided by the number of values.
pub fn average_score(scores: &BTreeMap<Path, Score>) -> Score {
    if scores.is_empty() {
        return 0.0;
    }
    let total: Score = scores.values().sum();
    total / scores.len() as Score
}

fn normalize_query(query: &str) -> String {
    query.trim().to_lowercase()
}

fn score_scalar(value: &str, query: &str) -> Score {
    if query.is_empty() {
        return 0.0;
    }
    let value = value.trim().to_lowercase();
    strsim::jaro_winkler(&value, query) as Score
}

fn walk_peek<'mem, 'facet>(
    peek: Peek<'mem, 'facet>,
    path: &mut Path,
    query: &str,
    scores: &mut BTreeMap<Path, Score>,
) {
    let peek = MaybeMut::Not(peek);
    let Ok(peek) = peek.read() else { panic!() };
    let peek = peek.as_peek();
    if matches!(peek.shape().def, Def::Scalar) {
        let value = peek.to_string();
        let score = score_scalar(&value, query);
        scores.insert(path.clone(), score);
        return;
    }

    if let Ok(pointer) = peek.into_pointer() {
        if let Some(inner) = pointer.borrow_inner() {
            path.push(PathStep::Deref);
            walk_peek(inner, path, query, scores);
            path.pop();
        }
        return;
    }

    if let Ok(s) = peek.into_struct() {
        for index in 0..s.ty().fields.len() {
            if let Ok(child) = s.field(index) {
                path.push(PathStep::Field(index as u32));
                walk_peek(child, path, query, scores);
                path.pop();
            }
        }
        return;
    }

    if let Ok(e) = peek.into_enum() {
        if let (Ok(variant_index), Ok(variant)) = (e.variant_index(), e.active_variant()) {
            path.push(PathStep::Variant(variant_index as u32));
            for index in 0..variant.data.fields.len() {
                if let Ok(Some(child)) = e.field(index) {
                    path.push(PathStep::Field(index as u32));
                    walk_peek(child, path, query, scores);
                    path.pop();
                }
            }
            path.pop();
        }
        return;
    }

    if let Ok(list) = peek.into_list() {
        for (index, item) in list.iter().enumerate() {
            path.push(PathStep::Index(index as u32));
            walk_peek(item, path, query, scores);
            path.pop();
        }
        return;
    }

    if let Ok(opt) = peek.into_option() {
        if let Some(inner) = opt.value() {
            path.push(PathStep::OptionSome);
            walk_peek(inner, path, query, scores);
            path.pop();
        }
        return;
    }

    if let Ok(tuple) = peek.into_tuple() {
        for index in 0..tuple.len() {
            if let Some(child) = tuple.field(index) {
                path.push(PathStep::Field(index as u32));
                walk_peek(child, path, query, scores);
                path.pop();
            }
        }
    }
}

fn walk_peek_selected<'mem, 'facet>(
    peek: Peek<'mem, 'facet>,
    path: &mut Path,
    query: &str,
    targets: &BTreeSet<Vec<PathStep>>,
    scores: &mut BTreeMap<Path, Score>,
) {
    if !targets.is_empty()
        && !targets
            .iter()
            .any(|target| steps_is_prefix(&path.steps, target))
    {
        return;
    }

    if matches!(peek.shape().def, Def::Scalar) {
        if targets.is_empty() || targets.contains(&path.steps) {
            let value = peek.to_string();
            let score = score_scalar(&value, query);
            scores.insert(path.clone(), score);
        }
        return;
    }

    if let Ok(pointer) = peek.into_pointer() {
        if let Some(inner) = pointer.borrow_inner() {
            path.push(PathStep::Deref);
            walk_peek_selected(inner, path, query, targets, scores);
            path.pop();
        }
        return;
    }

    if let Ok(s) = peek.into_struct() {
        for index in 0..s.ty().fields.len() {
            if let Ok(child) = s.field(index) {
                path.push(PathStep::Field(index as u32));
                walk_peek_selected(child, path, query, targets, scores);
                path.pop();
            }
        }
        return;
    }

    if let Ok(e) = peek.into_enum() {
        if let (Ok(variant_index), Ok(variant)) = (e.variant_index(), e.active_variant()) {
            path.push(PathStep::Variant(variant_index as u32));
            for index in 0..variant.data.fields.len() {
                if let Ok(Some(child)) = e.field(index) {
                    path.push(PathStep::Field(index as u32));
                    walk_peek_selected(child, path, query, targets, scores);
                    path.pop();
                }
            }
            path.pop();
        }
        return;
    }

    if let Ok(list) = peek.into_list() {
        for (index, item) in list.iter().enumerate() {
            path.push(PathStep::Index(index as u32));
            walk_peek_selected(item, path, query, targets, scores);
            path.pop();
        }
        return;
    }

    if let Ok(opt) = peek.into_option() {
        if let Some(inner) = opt.value() {
            path.push(PathStep::OptionSome);
            walk_peek_selected(inner, path, query, targets, scores);
            path.pop();
        }
        return;
    }

    if let Ok(tuple) = peek.into_tuple() {
        for index in 0..tuple.len() {
            if let Some(child) = tuple.field(index) {
                path.push(PathStep::Field(index as u32));
                walk_peek_selected(child, path, query, targets, scores);
                path.pop();
            }
        }
    }
}

fn steps_is_prefix(path_steps: &[PathStep], target_steps: &[PathStep]) -> bool {
    if path_steps.len() > target_steps.len() {
        return false;
    }
    path_steps
        .iter()
        .zip(target_steps.iter())
        .all(|(left, right)| left == right)
}
