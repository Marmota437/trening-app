mod storage;
mod user;
mod workout;

use chrono::{Days, Local};
use std::io;
use user::User;
use workout::{ExerciseEntry, SetEntry, Workout};

const USERS_FILE: &str = "users.json";
const WORKOUTS_FILE: &str = "entries.json";
const DEMO_EXERCISE: &str = "Bench Press";

fn main() -> io::Result<()> {
    let mut users = storage::load_users(USERS_FILE)?;
    if users.is_empty() {
        users = create_demo_profiles()?;
    }

    for user in users {
        println!("{} ({} cm)", user.name(), user.height_cm());
        if let Some(weight) = user.get_latest_weight() {
            println!(
                "  Najnowsza waga: {} kg ({} pomiary)",
                weight,
                user.get_weight_history().len()
            );
        }

        let mut history = storage::search_for_exercise(WORKOUTS_FILE, DEMO_EXERCISE, user.id())?;
        Workout::sort_workouts_by_date(&mut history);
        for workout in history {
            workout.display();
        }
    }

    Ok(())
}

fn create_demo_profiles() -> io::Result<Vec<User>> {
    let today = Local::now().date_naive();
    let yesterday = today - Days::new(1);
    let mut first_user = User::new(1, "Adam".into(), "adam@example.com".into(), 180.0);
    first_user.add_weight_entry(today, 79.5);
    first_user.add_weight_entry(yesterday, 80.0);

    let mut second_user = User::new(2, "Ola".into(), "ola@example.com".into(), 168.0);
    second_user.add_weight_entry(today, 64.5);
    second_user.add_weight_entry(yesterday, 65.0);

    for (user_id, weight_kg) in [(first_user.id(), 80.0), (second_user.id(), 40.0)] {
        if storage::search_for_exercise(WORKOUTS_FILE, DEMO_EXERCISE, user_id)?.is_empty() {
            let workout = Workout::new(
                today,
                vec![ExerciseEntry::new(
                    DEMO_EXERCISE.into(),
                    vec![SetEntry::new(weight_kg, 8)],
                )],
                user_id,
            );
            storage::save_to_file(&workout, WORKOUTS_FILE)?;
        }
    }

    let users = vec![first_user, second_user];
    storage::save_users(&users, USERS_FILE)?;
    Ok(users)
}
