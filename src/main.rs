mod storage;
mod workout;

use chrono::Local;
use workout::{ExerciseEntry, SetEntry, Workout};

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
    assert!(storage::clear_file("entries.json").is_ok());
    assert!(storage::save_to_file(&workout, "entries.json").is_ok());
    let loaded_workouts = storage::load_from_file("entries.json").unwrap();
    assert!(!loaded_workouts.is_empty());
    loaded_workouts[0].display();
    assert!(
        !storage::search_for_exercise("entries.json", "Bench Press")
            .unwrap()
            .is_empty()
    );
    Workout::sort_workouts_by_date(&mut loaded_workouts.clone());
    loaded_workouts[0].display();
    Workout::sort_workouts_by_exercise_name(&mut loaded_workouts.clone());
    loaded_workouts[0].display();
    Workout::sort_workouts_by_total_volume(&mut loaded_workouts.clone());
    loaded_workouts[0].display();
}
