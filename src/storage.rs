use crate::meal_plan::MealPlan;
use crate::user::User;
use crate::workout::Workout;
use crate::workout_plan::WorkoutPlan;
use serde::{Serialize, de::DeserializeOwned};
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};

pub(crate) fn save_to_file_workout(workout: &Workout, file_path: &str) -> io::Result<()> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(file_path)?;

    serde_json::to_writer(&file, workout)?;
    writeln!(&file)?;
    Ok(())
}

pub(crate) fn save_to_file_workout_plan(
    workout_plan: &WorkoutPlan,
    file_path: &str,
) -> io::Result<()> {
    append_plan(workout_plan, file_path)
}

pub(crate) fn save_meal_plan(plan: &MealPlan, file_path: &str) -> io::Result<()> {
    append_plan(plan, file_path)
}

fn append_plan(plan: &impl Serialize, file_path: &str) -> io::Result<()> {
    let mut line = serde_json::to_vec(plan)?;
    line.push(b'\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file_path)?
        .write_all(&line)
}

pub(crate) fn load_from_file_workout(file_path: &str) -> io::Result<Vec<Workout>> {
    let file = match OpenOptions::new().read(true).open(file_path) {
        Ok(f) => f,
        Err(e) => {
            if e.kind() == io::ErrorKind::NotFound {
                return Ok(Vec::new());
            } else {
                return Err(e);
            }
        }
    };
    let reader = io::BufReader::new(file);
    let mut workouts = Vec::new();

    for line in reader.lines() {
        let line = line?;
        let workout: Workout = serde_json::from_str(&line)?;
        workouts.push(workout);
    }

    Ok(workouts)
}

pub(crate) fn load_from_file_workout_plan(file_path: &str) -> io::Result<Vec<WorkoutPlan>> {
    let mut plans: Vec<WorkoutPlan> = load_plans(file_path)?;
    let mut seen = std::collections::HashSet::new();
    plans.reverse();
    plans.retain(|plan| {
        plan.editor
            .as_ref()
            .is_none_or(|editor| seen.insert(editor.id))
    });
    plans.reverse();
    Ok(plans)
}

pub(crate) fn load_meal_plans(file_path: &str) -> io::Result<Vec<MealPlan>> {
    load_plans(file_path)
}

fn load_plans<T: DeserializeOwned>(file_path: &str) -> io::Result<Vec<T>> {
    let file = match fs::File::open(file_path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };

    io::BufReader::new(file)
        .lines()
        .map(|line| Ok(serde_json::from_str(&line?)?))
        .collect()
}

pub(crate) fn load_users(file_path: &str) -> io::Result<Vec<User>> {
    match fs::read(file_path) {
        Ok(data) => Ok(serde_json::from_slice(&data)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

pub(crate) fn save_users(users: &[User], file_path: &str) -> io::Result<()> {
    let data = serde_json::to_vec_pretty(users)?;
    let temporary_path = format!("{file_path}.tmp");
    let mut temporary = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary_path)?;
    let result = temporary.write_all(&data).and_then(|()| {
        drop(temporary);
        fs::rename(&temporary_path, file_path)
    });
    if result.is_err() {
        let _ = fs::remove_file(&temporary_path);
    }
    result
}

pub(crate) fn search_for_exercise(
    file_path: &str,
    exercise_name: &str,
    user_id: u32,
) -> io::Result<Vec<Workout>> {
    let workouts = load_from_file_workout(file_path)?;
    let filtered_workouts: Vec<Workout> = workouts
        .into_iter()
        .filter(|workout| {
            workout.user_id() == user_id
                && workout
                    .exercises()
                    .iter()
                    .any(|exercise| exercise.name == exercise_name)
        })
        .collect();
    Ok(filtered_workouts)
}
