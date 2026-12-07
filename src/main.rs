use chrono::{NaiveDate, Local};
use std::fs::OpenOptions;
use std::io::{self, BufRead, Write};
use serde::{Deserialize, Serialize};
use serde_json;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Workout {
    date: NaiveDate,
    exercises: Vec<ExerciseEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct ExerciseEntry {
    name: String,
    sets: Vec<SetEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SetEntry {
    weight_kg: f32,
    reps: u8,
}

impl SetEntry {
    fn new(weight_kg: f32, reps: u8) -> Self {
        SetEntry {
            weight_kg,
            reps,
        }
    }
}

impl ExerciseEntry {
    fn new(name: String, sets: Vec<SetEntry>) -> Self {
        ExerciseEntry { name, sets }
    }
}

impl Workout {
    fn new(date: NaiveDate, exercises: Vec<ExerciseEntry>) -> Self {
        Workout { date, exercises }
    }

    fn save_to_file(&self, file_path: &str) -> io::Result<()> {
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(file_path)?;

        serde_json::to_writer(&file, &self)?;
        writeln!(&file)?;
        Ok(())
    }

    fn load_from_file(file_path: &str) -> io::Result<Vec<Workout>> {
        let file = match OpenOptions::new().read(true).open(file_path) {
            Ok(f) => f,
            Err(e) => if e.kind() == io::ErrorKind::NotFound {
                return Ok(Vec::new());
            } else {
                return Err(e);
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

    fn display(&self) {
        println!("Workout on {}:", self.date);
        for exercise in &self.exercises {
            println!("  Exercise: {}", exercise.name);
            for set in &exercise.sets {
                println!("    Set: {} kg x {} reps", set.weight_kg, set.reps);
            }
        }
    }

    fn clear_file(file_path: &str) -> io::Result<()> {
        OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(file_path)?;
        Ok(())
    }

    fn search_for_exercise(file_path: &str, exercise_name: &str) -> io::Result<Vec<Workout>> {
        let workouts = Workout::load_from_file(file_path)?;
        let filtered_workouts: Vec<Workout> = workouts
            .into_iter()
            .filter(|workout| {
                workout.exercises.iter().any(|exercise| exercise.name == exercise_name)
            })
            .collect();
        Ok(filtered_workouts)
    }

    fn sort_workouts_by_date(workouts: &mut Vec<Workout>) {
        workouts.sort_by(|a, b| a.date.cmp(&b.date));
    }

    fn sort_workouts_by_exercise_name(workouts: &mut Vec<Workout>) {
        workouts.sort_by(|a, b| {
            let a_exercises = a.exercises.iter().map(|e| &e.name).collect::<Vec<_>>();
            let b_exercises = b.exercises.iter().map(|e| &e.name).collect::<Vec<_>>();
            a_exercises.cmp(&b_exercises)
        });
    }
    
    fn sort_workouts_by_total_volume(workouts: &mut Vec<Workout>) {
        workouts.sort_by(|a, b| {
            let a_volume: u32 = a.exercises.iter().map(|e| e.sets.iter().map(|s| s.weight_kg as u32 * s.reps as u32).sum::<u32>()).sum();
            let b_volume: u32 = b.exercises.iter().map(|e| e.sets.iter().map(|s| s.weight_kg as u32 * s.reps as u32).sum::<u32>()).sum();
            a_volume.cmp(&b_volume)
        });
    }
}

fn main() {
    let workout = Workout::new(
        Local::now().date_naive(),
        vec![
            ExerciseEntry::new(
                "Bench Press".to_string(),
                vec![
                    SetEntry::new(80.0, 10),
                    SetEntry::new(85.0, 8),
                    SetEntry::new(90.0, 6),
                ],
            ),
            ExerciseEntry::new(
                "Squat".to_string(),
                vec![
                    SetEntry::new(100.0, 10),
                    SetEntry::new(110.0, 8),
                    SetEntry::new(120.0, 6),
                ],
            ),
        ],
    );
    assert!(Workout::clear_file("entries.json").is_ok());
    assert!(workout.save_to_file("entries.json").is_ok());
    let loaded_workouts = Workout::load_from_file("entries.json").unwrap();
    assert!(!loaded_workouts.is_empty());
    loaded_workouts[0].display();
    assert!(!Workout::search_for_exercise("entries.json", "Bench Press").unwrap().is_empty());
    Workout::sort_workouts_by_date(&mut loaded_workouts.clone());
    loaded_workouts[0].display();
    Workout::sort_workouts_by_exercise_name(&mut loaded_workouts.clone());
    loaded_workouts[0].display();
    Workout::sort_workouts_by_total_volume(&mut loaded_workouts.clone());
    loaded_workouts[0].display();

}