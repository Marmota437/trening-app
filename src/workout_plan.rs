use crate::exercise_catalog::Exercise;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct WorkoutPlan {
    user_id: u32,
    name: String,
    plan: Vec<PlannedDay>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) editor: Option<crate::plan_request::PlanEditor>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    exercise_id: Option<String>,
    min_reps: u8,
    max_reps: u8,
    sets: u8, // number of sets for this exercise
}
#[derive(Deserialize)]
struct PlannedExerciseData {
    name: String,
    #[serde(default)]
    exercise_id: Option<String>,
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
            exercise_id: None,
            min_reps,
            max_reps,
            sets,
        })
    }
}

impl TryFrom<PlannedExerciseData> for PlannedExercise {
    type Error = &'static str;

    fn try_from(data: PlannedExerciseData) -> Result<Self, Self::Error> {
        let mut exercise = Self::new(data.name, data.min_reps, data.max_reps, data.sets)?;
        exercise.exercise_id = data.exercise_id;
        Ok(exercise)
    }
}

impl WorkoutPlan {
    pub(crate) fn new(user_id: u32, name: String, plan: Vec<PlannedDay>) -> Self {
        WorkoutPlan {
            user_id,
            name,
            plan,
            editor: None,
        }
    }

    pub(crate) fn user_id(&self) -> u32 {
        self.user_id
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn days(&self) -> &[PlannedDay] {
        &self.plan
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

    pub(crate) fn slot_id(&self, index: usize) -> Option<&str> {
        self.exercises.get(index)?.exercise_id.as_deref()
    }

    pub(crate) fn exercise_ids(&self) -> impl Iterator<Item = &str> {
        self.exercises
            .iter()
            .filter_map(|exercise| exercise.exercise_id.as_deref())
    }

    pub(crate) fn assign_exercise(&mut self, index: usize, exercise: &Exercise) {
        self.exercises[index].name.clone_from(&exercise.name);
        self.exercises[index].exercise_id = Some(exercise.id.clone());
    }

    pub(crate) fn resolve_catalog(&mut self, choices: &[&Exercise]) -> std::io::Result<()> {
        for entry in &mut self.exercises {
            let exercise = choices
                .iter()
                .find(|exercise| {
                    exercise.id == entry.name
                        || exercise.name.eq_ignore_ascii_case(entry.name.trim())
                })
                .ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("Exercise is outside the selected catalog: {}", entry.name),
                    )
                })?;
            entry.name.clone_from(&exercise.name);
            entry.exercise_id = Some(exercise.id.clone());
        }
        Ok(())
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
