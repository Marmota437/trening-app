use crate::exercise_catalog::{self, Exercise};
use crate::{ai, workout_plan::PlannedDay};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io;

const EXERCISE_NAMING: &str = "Use standard exercise names from the exercise catalog. Choose a familiar alternative if unsure about a variation.";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Experience {
    Beginner,
    Intermediate,
    Advanced,
    Pro,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Goal {
    GeneralFitness,
    Strength,
    MuscleGain,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct PlanRequest {
    experience: Experience,
    goal: Goal,
    days: usize,
    exercises_per_day: Option<usize>,
    session_minutes: u16,
    equipment: Vec<String>,
    split: String,
    #[serde(default = "prefer_variety")]
    vary_equipment: bool,
}

fn prefer_variety() -> bool {
    true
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
    pub(crate) fn generate(&self) -> io::Result<Vec<PlannedDay>> {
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
                    "Cable",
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
            "{experience}, goal: {goal}, {} days per week, {} minutes per session, available equipment: {}, exactly {count} exercises per session",
            self.days,
            self.session_minutes,
            self.equipment.join(", ")
        );

        let split_id = if self.split == "auto" {
            ai::choose_split(&requirements, &splits)?
        } else {
            self.split.clone()
        };
        let split = splits
            .iter()
            .find(|split| split.id == split_id)
            .ok_or_else(|| invalid("The selected split does not match the number of days"))?;

        let choices = exercise_catalog::shortlist(
            &self.equipment,
            matches!(self.experience, Experience::Beginner),
        );
        if choices.len() < count {
            return Err(invalid(
                "Too few catalog exercises match the selected equipment.",
            ));
        }
        let catalog = exercise_catalog::prompt_list(&choices);
        let catalog_rules = format!(
            "Use only these catalog entries. In the exercise_id field (or name field for a single workout), return the exact ID before the first separator. Catalog columns: ID | name | equipment | primary muscles.\n{catalog}"
        );
        let schedule = split.sessions.join(" / ");
        let exercise_rules = "Use only the listed equipment. \
            For beginners, prefer simple movements across the available equipment. \
            For experienced lifters, increase technical complexity only when it serves the goal. \
            Choose distinct exercises within the session; repeating a main lift across days is fine. \
            For full-body sessions with at least three exercises, start with one lower-body exercise, one upper-body push, and one upper-body pull. \
            Use remaining slots for complementary movements, such as a hip hinge or core exercise. \
            Fit sets and rest into the session duration.";
        let variety = if self.vary_equipment && count >= 2 {
            "Use at least two equipment types within each session when suitable options exist. Avoid an all-cable session when suitable alternatives are available."
        } else {
            ""
        };
        if ai::uses_gemini()? {
            let prompt = format!(
                "Plan a complete training week. {requirements}. Ordered session types: {schedule}. \
                 {exercise_rules} {EXERCISE_NAMING} {variety} \
                 Vary at least half the exercises compared with any earlier session. {catalog_rules}"
            );
            let generate = |prompt: &str| {
                let mut days = ai::generate_week(prompt, &split.sessions, count)?;
                for day in &mut days {
                    day.resolve_catalog(&choices)?;
                }
                for (index, day) in days.iter().enumerate() {
                    validate_session(day, &days[..index], count).map_err(|error| {
                        io::Error::new(error.kind(), format!("Day {}: {error}", index + 1))
                    })?;
                }
                Ok::<_, io::Error>(days)
            };
            return match generate(&prompt) {
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
                    ) =>
                {
                    generate(&format!(
                        "{prompt} Fix this problem from the previous draft: {error}"
                    ))
                }
                result => result,
            };
        }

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
                "{focus} workout, {requirements}. Generate only day {day_number} of {}. Weekly split: {schedule}. {exercise_rules} {EXERCISE_NAMING} {variety} Previous sessions used these exercises: {earlier}. Vary at least half the exercises compared with any earlier session. {catalog_rules}",
                self.days
            );
            let generate = |prompt: &str| {
                let mut day = ai::generate_day(&name, prompt)?;
                day.resolve_catalog(&choices)?;
                validate_session(&day, &days, count)?;
                Ok::<_, io::Error>(day)
            };
            let day = match generate(&prompt) {
                Err(error)
                    if matches!(
                        error.kind(),
                        io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof
                    ) =>
                {
                    generate(&format!(
                        "{prompt} Fix this problem from the previous attempt: {error}"
                    ))
                }
                result => result,
            }
            .map_err(|error| io::Error::new(error.kind(), format!("Day {day_number}: {error}")))?;
            days.push(day);
        }
        Ok(days)
    }

    pub(crate) fn options(
        &self,
        day: &PlannedDay,
        index: usize,
    ) -> io::Result<Vec<&'static Exercise>> {
        day.slot_id(index)
            .ok_or_else(|| invalid("Unknown catalog exercise"))?;
        let mut choices: Vec<_> = exercise_catalog::available(&self.equipment)
            .filter(|exercise| !day.exercise_ids().any(|id| id == exercise.id))
            .collect();
        choices.sort_by_key(|exercise| &exercise.name);
        Ok(choices)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct PlanEditor {
    pub(crate) id: u64,
    pub(crate) settings: PlanRequest,
    pub(crate) changes: Vec<ExerciseChange>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub(crate) struct ExerciseChange {
    pub(crate) day_index: usize,
    pub(crate) exercise_index: usize,
    from_id: String,
    from_name: String,
    to_id: String,
    to_name: String,
    source: ChangeSource,
    changed_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum ChangeSource {
    Ai,
    Manual,
}

impl PlanEditor {
    pub(crate) fn change_exercise(
        &mut self,
        days: &mut [PlannedDay],
        day_index: usize,
        exercise_index: usize,
        selected_id: Option<&str>,
    ) -> io::Result<()> {
        let day = days
            .get_mut(day_index)
            .ok_or_else(|| invalid("Unknown day"))?;
        let from_id = day
            .slot_id(exercise_index)
            .ok_or_else(|| invalid("Unknown catalog exercise"))?;
        let original = exercise_catalog::available(&self.settings.equipment)
            .find(|exercise| exercise.id == from_id)
            .ok_or_else(|| invalid("The current exercise is missing from the catalog."))?;
        let options = self.settings.options(day, exercise_index)?;
        let (replacement, source) = if let Some(id) = selected_id {
            let exercise = options
                .into_iter()
                .find(|exercise| exercise.id == id)
                .ok_or_else(|| {
                    invalid("Choose a different exercise from the available catalog.")
                })?;
            (exercise, ChangeSource::Manual)
        } else {
            let mut candidates: Vec<_> = options
                .into_iter()
                .filter(|exercise| {
                    exercise
                        .muscles
                        .iter()
                        .any(|muscle| original.muscles.contains(muscle))
                        && !self.changes.iter().any(|change| {
                            change.day_index == day_index
                                && change.exercise_index == exercise_index
                                && (change.from_id == exercise.id || change.to_id == exercise.id)
                        })
                })
                .collect();
            if candidates.is_empty() {
                return Err(invalid(
                    "No unused catalog replacements for the same muscle group are available.",
                ));
            }
            if self.settings.vary_equipment {
                candidates.sort_by_key(|exercise| exercise.equipment == original.equipment);
            }
            candidates.truncate(20);
            let choices = exercise_catalog::prompt_list(&candidates);
            let preferred_equipment = if self.settings.vary_equipment {
                "Prefer a different equipment type if suitable."
            } else {
                ""
            };
            let prompt = format!(
                "Choose one substitute for {}. Use only a catalog ID from the following list and return it in the name field of the workout array. {preferred_equipment}\n{choices}",
                original.name
            );
            let allowed_ids: Vec<_> = candidates
                .iter()
                .map(|exercise| exercise.id.as_str())
                .collect();
            let id = ai::replacement_name(&prompt, &allowed_ids)?;
            let exercise = candidates.into_iter().find(|exercise| exercise.id == id)
                .ok_or_else(|| invalid("AI chose a replacement outside the allowed catalog. Try again or choose manually."))?;
            (exercise, ChangeSource::Ai)
        };
        let change = ExerciseChange {
            day_index,
            exercise_index,
            from_id: original.id.clone(),
            from_name: original.name.clone(),
            to_id: replacement.id.clone(),
            to_name: replacement.name.clone(),
            source,
            changed_at: chrono::Utc::now(),
        };
        day.assign_exercise(exercise_index, replacement);
        self.changes.push(change);
        Ok(())
    }
}

fn validate_session(day: &PlannedDay, earlier_days: &[PlannedDay], count: usize) -> io::Result<()> {
    let invalid_session = |message| io::Error::new(io::ErrorKind::InvalidData, message);
    if day.exercise_names().count() != count {
        return Err(invalid_session(format!(
            "Expected exactly {count} exercises."
        )));
    }

    let names: HashSet<_> = day.exercise_names().map(normalize_exercise).collect();
    if names.len() != count || names.contains("") {
        return Err(invalid_session(
            "The session contains duplicate or blank exercise names.".into(),
        ));
    }
    for (index, earlier) in earlier_days.iter().enumerate() {
        let overlap = earlier
            .exercise_names()
            .map(normalize_exercise)
            .filter(|name| names.contains(name))
            .count();
        if overlap > count / 2 {
            return Err(invalid_session(format!(
                "Too many exercises repeat from day {}. Replace at least {} exercises.",
                index + 1,
                overlap - count / 2
            )));
        }
    }
    Ok(())
}

fn normalize_exercise(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
