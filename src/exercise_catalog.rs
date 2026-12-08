use serde::Serialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(serde::Deserialize, Serialize)]
pub(crate) struct Exercise {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) equipment: String,
    pub(crate) muscles: Vec<String>,
    level: String,
    bench: bool,
}

// Strength entries from the public-domain Free Exercise DB:
// https://github.com/yuhonas/free-exercise-db
static CATALOG: LazyLock<Vec<Exercise>> = LazyLock::new(|| {
    include_str!("../data/exercises.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).expect("valid bundled exercise"))
        .collect()
});

pub(crate) fn available(equipment: &[String]) -> impl Iterator<Item = &'static Exercise> {
    CATALOG.iter().filter(move |exercise| {
        equipment.contains(&exercise.equipment)
            && (!exercise.bench || equipment.iter().any(|item| item == "Bench"))
    })
}

pub(crate) fn shortlist(equipment: &[String], beginner: bool) -> Vec<&'static Exercise> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    for exercise in available(equipment) {
        groups
            .entry((&exercise.muscles[0], &exercise.equipment))
            .or_default()
            .push(exercise);
    }
    for exercises in groups.values_mut() {
        exercises.sort_by_key(|exercise| {
            (
                beginner && exercise.level != "beginner",
                exercise.name.len(),
                &exercise.name,
            )
        });
    }
    let mut choices = Vec::new();
    for index in 0.. {
        let start = choices.len();
        for group in groups.values() {
            if let Some(exercise) = group.get(index) {
                choices.push(*exercise);
                if choices.len() == 72 {
                    return choices;
                }
            }
        }
        if choices.len() == start {
            return choices;
        }
    }
    choices
}

pub(crate) fn prompt_list(exercises: &[&Exercise]) -> String {
    exercises
        .iter()
        .map(|exercise| {
            format!(
                "{} | {} | {} | {}",
                exercise.id,
                exercise.name,
                exercise.equipment,
                exercise.muscles.join("/")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}
