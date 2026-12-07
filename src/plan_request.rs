use crate::{ai, workout_plan::PlannedDay};
use serde::Deserialize;
use std::io;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Experience {
    Beginner,
    Intermediate,
    Advanced,
    Pro,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Goal {
    GeneralFitness,
    Strength,
    MuscleGain,
}

#[derive(Deserialize)]
pub(crate) struct PlanRequest {
    experience: Experience,
    goal: Goal,
    days: usize,
    exercises_per_day: Option<usize>,
    session_minutes: u16,
    equipment: Vec<String>,
    split: String,
}

pub(crate) struct Split {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    sessions: Vec<&'static str>,
}

pub(crate) fn available_splits(days: usize) -> io::Result<Vec<Split>> {
    if !(1..=7).contains(&days) {
        return Err(invalid("Training days must be between 1 and 7"));
    }
    let mut splits = vec![Split {
        id: "full_body",
        label: "Full Body",
        sessions: vec!["Full Body"; days],
    }];
    if days >= 2 {
        splits.push(Split {
            id: "upper_lower",
            label: "Upper / Lower",
            sessions: ["Upper", "Lower"].into_iter().cycle().take(days).collect(),
        });
    }
    if days == 3 || days >= 5 {
        splits.push(Split {
            id: "push_pull_legs",
            label: "Push / Pull / Legs",
            sessions: ["Push", "Pull", "Legs"]
                .into_iter()
                .cycle()
                .take(days)
                .collect(),
        });
    }
    if days == 4 {
        splits.push(Split {
            id: "upper_lower_push_pull",
            label: "Upper / Lower / Push / Pull",
            sessions: vec!["Upper", "Lower", "Push", "Pull"],
        });
        splits.push(Split {
            id: "lower_push_pull_full",
            label: "Lower / Push / Pull / Full Body",
            sessions: vec!["Lower", "Push", "Pull", "Full Body"],
        });
    }
    Ok(splits)
}

impl PlanRequest {
    pub(crate) fn generate(self) -> io::Result<Vec<PlannedDay>> {
        let splits = available_splits(self.days)?;
        if !(15..=120).contains(&self.session_minutes) {
            return Err(invalid("Session length must be between 15 and 120 minutes"));
        }
        let count = self
            .exercises_per_day
            .unwrap_or(match self.session_minutes {
                15..=30 => 3,
                31..=45 => 4,
                _ => 5,
            });
        if !(1..=8).contains(&count) {
            return Err(invalid("Exercises per day must be between 1 and 8"));
        }
        if self.equipment.is_empty()
            || self.equipment.iter().any(|equipment| {
                ![
                    "Bodyweight",
                    "Dumbbells",
                    "Bench",
                    "Barbell",
                    "Machines",
                    "Resistance bands",
                ]
                .contains(&equipment.as_str())
            })
        {
            return Err(invalid("Select equipment from the available options"));
        }

        let experience = match self.experience {
            Experience::Beginner => "beginner",
            Experience::Intermediate => "intermediate",
            Experience::Advanced => "advanced",
            Experience::Pro => "pro",
        };
        let goal = match self.goal {
            Goal::GeneralFitness => "general fitness",
            Goal::Strength => "strength",
            Goal::MuscleGain => "muscle gain",
        };
        let requirements = format!(
            "{experience}, goal: {goal}, {} days per week, {} minutes per session, equipment: {}, exactly {count} exercises per session",
            self.days,
            self.session_minutes,
            self.equipment.join(", ")
        );

        let split_id = if self.split == "auto" {
            ai::choose_split(&requirements, &splits)?
        } else {
            self.split
        };
        let split = splits
            .iter()
            .find(|split| split.id == split_id)
            .ok_or_else(|| invalid("The selected split does not match the number of days"))?;

        let schedule = split.sessions.join(" / ");
        let mut days: Vec<PlannedDay> = Vec::with_capacity(self.days);
        for (index, focus) in split.sessions.iter().enumerate() {
            let day_number = index + 1;
            let name = format!("{day_number} — {focus}");
            let earlier = days
                .iter()
                .flat_map(PlannedDay::exercise_names)
                .collect::<Vec<_>>()
                .join(", ");
            let prompt = format!(
                "{focus} workout, {requirements}. Generate only day {day_number} of {}. Weekly split: {schedule}. Earlier exercises: {earlier}.",
                self.days
            );
            let day = ai::generate_day(&name, &prompt)?;
            if day.exercise_names().count() != count {
                return Err(io::Error::other(format!(
                    "Day {day_number}: the model did not return exactly {count} exercises. Try generating again."
                )));
            }
            days.push(day);
        }
        Ok(days)
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
