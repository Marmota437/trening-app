use crate::user::User;
use crate::workout::Workout;
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, Write};

pub(crate) fn save_to_file(workout: &Workout, file_path: &str) -> io::Result<()> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(file_path)?;

    serde_json::to_writer(&file, workout)?;
    writeln!(&file)?;
    Ok(())
}

pub(crate) fn load_from_file(file_path: &str) -> io::Result<Vec<Workout>> {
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
    let workouts = load_from_file(file_path)?;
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
