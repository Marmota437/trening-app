use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WorkoutPlan {
    user_id: u32,
    name: String,
    plan: Vec<PlannedDay>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PlannedDay {
    name: String, // e.g.. A, B, C, D
    exercises: Vec<PlannedExercise>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "PlannedExerciseData")]
pub(crate) struct PlannedExercise {
    name: String,
    min_reps: u8,
    max_reps: u8,
    sets: u8, // number of sets for this exercise
}
#[derive(Deserialize)]
struct PlannedExerciseData {
    name: String,
    min_reps: u8,
    max_reps: u8,
    sets: u8,
}

impl PlannedExercise {
    pub(crate) fn new(
        name: String,
        min_reps: u8,
        max_reps: u8,
        sets: u8,
    ) -> Result<Self, &'static str> {
        if min_reps > max_reps {
            return Err("min_reps cannot be greater than max_reps");
        }

        if sets == 0 {
            return Err("sets must be at least 1");
        }

        Ok(Self {
            name,
            min_reps,
            max_reps,
            sets,
        })
    }
}

impl TryFrom<PlannedExerciseData> for PlannedExercise {
    type Error = &'static str;

    fn try_from(data: PlannedExerciseData) -> Result<Self, Self::Error> {
        Self::new(data.name, data.min_reps, data.max_reps, data.sets)
    }
}

impl WorkoutPlan {
    pub(crate) fn new(user_id: u32, name: String, plan: Vec<PlannedDay>) -> Self {
        WorkoutPlan {
            user_id,
            name,
            plan,
        }
    }

    pub(crate) fn user_id(&self) -> u32 {
        self.user_id
    }

    pub(crate) fn display(&self) {
        println!("  {}", self.name);
        for day in &self.plan {
            day.display();
        }
    }
}

impl PlannedDay {
    pub(crate) fn new(name: String, exercises: Vec<PlannedExercise>) -> Self {
        PlannedDay { name, exercises }
    }

    pub(crate) fn exercise_names(&self) -> impl Iterator<Item = &str> {
        self.exercises.iter().map(|exercise| exercise.name.as_str())
    }

    pub(crate) fn display(&self) {
        println!("    Day {}", self.name);
        for exercise in &self.exercises {
            println!(
                "      {} — {} × {}–{}",
                exercise.name, exercise.sets, exercise.min_reps, exercise.max_reps
            );
        }
    }
}
