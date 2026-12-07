mod meal_plan;
mod storage;
mod user;
mod workout;
mod workout_plan;

use chrono::{Days, Local};
use meal_plan::{Food, Ingredient, MealPlan, Nutrition, PlannedMeal};
use std::io;
use user::User;
use workout::{ExerciseEntry, SetEntry, Workout};
use workout_plan::{PlannedDay, PlannedExercise, WorkoutPlan};

const USERS_FILE: &str = "users.json";
const WORKOUTS_FILE: &str = "entries.json";
const DEMO_EXERCISE: &str = "Bench Press";
const WORKOUT_PLAN_FILE: &str = "workout_plans.json";
const MEAL_PLAN_FILE: &str = "meal_plans.jsonl";

fn main() -> io::Result<()> {
    let mut users = storage::load_users(USERS_FILE)?;
    if users.is_empty() {
        users = create_demo_profiles()?;
    }

    let mut workout_plans = storage::load_from_file_workout_plan(WORKOUT_PLAN_FILE)?;
    if workout_plans.is_empty() && users.iter().any(|user| user.id() == 1) {
        let plan = create_demo_workout_plan()?;
        storage::save_to_file_workout_plan(&plan, WORKOUT_PLAN_FILE)?;
        workout_plans.push(plan);
    }

    let foods = demo_foods();
    let mut meal_plans = storage::load_meal_plans(MEAL_PLAN_FILE)?;
    if meal_plans.is_empty() && users.iter().any(|user| user.id() == 1) {
        let plan = create_demo_meal_plan();
        storage::save_meal_plan(&plan, MEAL_PLAN_FILE)?;
        meal_plans.push(plan);
    }

    for user in users {
        println!("{} ({} cm)", user.name(), user.height_cm());
        if let Some(weight) = user.get_latest_weight() {
            println!(
                "  Latest weight: {} kg ({} measurements)",
                weight,
                user.get_weight_history().len()
            );
        }

        for plan in workout_plans
            .iter()
            .filter(|plan| plan.user_id() == user.id())
        {
            plan.display();
        }

        for plan in meal_plans.iter().filter(|plan| plan.user_id == user.id()) {
            plan.display(&foods)?;
        }

        let mut history = storage::search_for_exercise(WORKOUTS_FILE, DEMO_EXERCISE, user.id())?;
        Workout::sort_workouts_by_date(&mut history);
        for workout in history {
            workout.display();
        }
    }

    Ok(())
}

fn demo_foods() -> [Food; 2] {
    [
        Food {
            id: 1,
            name: "Oats",
            per_100_g: Nutrition {
                kcal: 370.0,
                protein_g: 13.0,
                carbs_g: 60.0,
                fat_g: 7.0,
            },
        },
        Food {
            id: 2,
            name: "Plain yogurt",
            per_100_g: Nutrition {
                kcal: 60.0,
                protein_g: 4.0,
                carbs_g: 5.0,
                fat_g: 2.5,
            },
        },
    ]
}

fn create_demo_meal_plan() -> MealPlan {
    MealPlan {
        user_id: 1,
        date: Local::now().date_naive(),
        meals: vec![PlannedMeal {
            name: "Breakfast".into(),
            ingredients: vec![
                Ingredient {
                    food_id: 1,
                    grams: 60.0,
                },
                Ingredient {
                    food_id: 2,
                    grams: 150.0,
                },
            ],
        }],
    }
}

fn create_demo_workout_plan() -> io::Result<WorkoutPlan> {
    let bench_press = PlannedExercise::new("Bench Press".into(), 8, 12, 3)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let squat = PlannedExercise::new("Squat".into(), 6, 10, 3)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;

    Ok(WorkoutPlan::new(
        1,
        "Plan A/B".into(),
        vec![
            PlannedDay::new("A".into(), vec![bench_press]),
            PlannedDay::new("B".into(), vec![squat]),
        ],
    ))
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
            storage::save_to_file_workout(&workout, WORKOUTS_FILE)?;
        }
    }

    let users = vec![first_user, second_user];
    storage::save_users(&users, USERS_FILE)?;
    Ok(users)
}
