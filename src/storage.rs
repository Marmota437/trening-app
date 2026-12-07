use crate::workout::Workout;
use std::fs::OpenOptions;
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

pub(crate) fn clear_file(file_path: &str) -> io::Result<()> {
    OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(file_path)?;
    Ok(())
}

pub(crate) fn search_for_exercise(
    file_path: &str,
    exercise_name: &str,
) -> io::Result<Vec<Workout>> {
    let workouts = load_from_file(file_path)?;
    let filtered_workouts: Vec<Workout> = workouts
        .into_iter()
        .filter(|workout| {
            workout
                .exercises()
                .iter()
                .any(|exercise| exercise.name == exercise_name)
        })
        .collect();
    Ok(filtered_workouts)
}
