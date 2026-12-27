mod ai;
mod auth;
mod db;
mod exercise_catalog;
mod gemini;
mod meal_plan;
mod plan_request;
mod storage;
mod user;
mod web;
mod workout;
mod workout_plan;
mod workout_plan_repository;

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
const MEAL_PLAN_FILE: &str = "meal_plans.json";
const PLAN_USAGE: &str = "Usage: cargo run -- plan [--days 1-7] \"workout description\"";

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1).peekable();
    if let Some(command) = args.next() {
        return match command.as_str() {
            "serve" => web::serve(),
            "plan" => {
                let day_count = if args.peek().is_some_and(|arg| arg == "--days") {
                    args.next();
                    args.next()
                        .and_then(|value| value.parse::<usize>().ok())
                        .filter(|count| (1..=7).contains(count))
                        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, PLAN_USAGE))?
                } else {
                    1
                };
                generate_workout_plan(day_count, &args.collect::<Vec<_>>().join(" "))
            }
            _ => Err(io::Error::new(io::ErrorKind::InvalidInput, PLAN_USAGE)),
        };
    }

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

fn generate_workout_plan(day_count: usize, prompt: &str) -> io::Result<()> {
    if prompt.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Provide a workout description after the plan command",
        ));
    }

    let mut days: Vec<PlannedDay> = Vec::with_capacity(day_count);
    for number in 1..=day_count {
        let name = if day_count == 1 {
            "A".into()
        } else {
            number.to_string()
        };
        let session_prompt = if day_count == 1 {
            prompt.to_owned()
        } else {
            println!("Generating day {number} of {day_count}...");
            let previous_sessions = days
                .iter()
                .enumerate()
                .map(|(index, day)| {
                    format!(
                        "Day {}: {}",
                        index + 1,
                        day.exercise_names().collect::<Vec<_>>().join(", ")
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            format!(
                "User request: {prompt}\nGenerate only day {number} of {day_count}. Choose exercises for this session that fit the requested split, equipment, and schedule. If the user leaves the split open, choose one that suits their goal. Earlier sessions: {}.",
                if previous_sessions.is_empty() {
                    "none yet"
                } else {
                    &previous_sessions
                }
            )
        };
        days.push(ai::generate_day(&name, &session_prompt).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("Could not generate day {number}: {error}"),
            )
        })?);
    }

    println!("Generated workout draft");
    for day in &days {
        day.display();
    }

    let users = storage::load_users(USERS_FILE)?;
    if users.is_empty() {
        println!("Run cargo run first to create profiles before saving a plan.");
        return Ok(());
    }

    println!("Enter a user ID to save this draft, or press Enter to discard it:");
    for user in &users {
        println!("  {} — {}", user.id(), user.name());
    }

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    if input.trim().is_empty() {
        return Ok(());
    }

    let user = input
        .trim()
        .parse::<u32>()
        .ok()
        .and_then(|id| users.iter().find(|user| user.id() == id))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Unknown user ID"))?;
    let plan = WorkoutPlan::new(user.id(), "AI workout".into(), days);
    storage::save_to_file_workout_plan(&plan, WORKOUT_PLAN_FILE)?;
    println!("Saved workout plan for {}.", user.name());
    Ok(())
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
