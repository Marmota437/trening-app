use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Workout {
    date: NaiveDate,
    exercises: Vec<ExerciseEntry>,
    #[serde(default = "legacy_user_id")]
    user_id: u32,
}

fn legacy_user_id() -> u32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ExerciseEntry {
    pub(crate) name: String,
    sets: Vec<SetEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct SetEntry {
    weight_kg: f32,
    reps: u8,
}

impl SetEntry {
    pub(crate) fn new(weight_kg: f32, reps: u8) -> Self {
        SetEntry { weight_kg, reps }
    }
}

impl ExerciseEntry {
    pub(crate) fn new(name: String, sets: Vec<SetEntry>) -> Self {
        ExerciseEntry { name, sets }
    }
}

impl Workout {
    pub(crate) fn new(date: NaiveDate, exercises: Vec<ExerciseEntry>, user_id: u32) -> Self {
        Workout {
            date,
            exercises,
            user_id,
        }
    }

    pub(crate) fn exercises(&self) -> &[ExerciseEntry] {
        &self.exercises
    }

    pub(crate) fn user_id(&self) -> u32 {
        self.user_id
    }

    pub(crate) fn display(&self) {
        println!("Workout on {}:", self.date);
        for exercise in &self.exercises {
            println!("  Exercise: {}", exercise.name);
            for set in &exercise.sets {
                println!("    Set: {} kg x {} reps", set.weight_kg, set.reps);
            }
        }
    }

    pub(crate) fn sort_workouts_by_date(workouts: &mut Vec<Workout>) {
        workouts.sort_by(|a, b| a.date.cmp(&b.date));
    }

    pub(crate) fn sort_workouts_by_exercise_name(workouts: &mut Vec<Workout>) {
        workouts.sort_by(|a, b| {
            let a_exercises = a.exercises.iter().map(|e| &e.name).collect::<Vec<_>>();
            let b_exercises = b.exercises.iter().map(|e| &e.name).collect::<Vec<_>>();
            a_exercises.cmp(&b_exercises)
        });
    }

    pub(crate) fn sort_workouts_by_total_volume(workouts: &mut Vec<Workout>) {
        workouts.sort_by(|a, b| {
            let a_volume: u32 = a
                .exercises
                .iter()
                .map(|e| {
                    e.sets
                        .iter()
                        .map(|s| s.weight_kg as u32 * s.reps as u32)
                        .sum::<u32>()
                })
                .sum();
            let b_volume: u32 = b
                .exercises
                .iter()
                .map(|e| {
                    e.sets
                        .iter()
                        .map(|s| s.weight_kg as u32 * s.reps as u32)
                        .sum::<u32>()
                })
                .sum();
            a_volume.cmp(&b_volume)
        });
    }
}
