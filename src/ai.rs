use crate::plan_request::Split;
use crate::workout_plan::{PlannedDay, PlannedExercise};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{env, io, process::Command};

const MODEL_URL: &str = "http://127.0.0.1:8080/v1/chat/completions";

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
    finish_reason: Option<String>,
}

#[derive(Deserialize)]
struct Message {
    content: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ModelResponse {
    Error { error: String },
    Plan { workout: Vec<GeneratedExercise> },
}

#[derive(Deserialize)]
struct GeneratedExercise {
    #[serde(alias = "exercise_id")]
    name: String,
    sets: u8,
    reps: String,
}

pub(crate) fn uses_gemini() -> io::Result<bool> {
    match env::var("AI_PROVIDER").as_deref() {
        Err(env::VarError::NotPresent) | Ok("local") => Ok(false),
        Ok("gemini") => Ok(true),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "AI_PROVIDER must be local or gemini.",
        )),
    }
}

fn complete(request: Value) -> io::Result<String> {
    if uses_gemini()? {
        let schema = request
            .pointer("/response_format/schema")
            .cloned()
            .unwrap_or_else(|| {
                json!({"type": "object", "properties": {"workout": exercise_array_schema()},
                   "required": ["workout"], "additionalProperties": false})
            });
        return crate::gemini::complete(&request, schema);
    }

    let request = request.to_string();

    let output = Command::new("curl")
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--max-time",
            "120",
            "--header",
            "Content-Type: application/json",
            "--data-binary",
            &request,
            MODEL_URL,
        ])
        .output()
        .map_err(|error| io::Error::other(format!("Could not run curl: {error}")))?;

    if !output.status.success() {
        let details = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(format!(
            "Model request failed. Check that llama-server is running on port 8080. {}",
            details.trim()
        )));
    }

    let response: ChatResponse = serde_json::from_slice(&output.stdout)?;
    let choice = response
        .choices
        .into_iter()
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Empty model response"))?;
    if choice.finish_reason.as_deref() == Some("length") {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "The model reached its response limit before finishing the JSON.",
        ));
    }
    Ok(choice.message.content)
}

pub(crate) fn choose_split(requirements: &str, splits: &[Split]) -> io::Result<String> {
    let ids: Vec<_> = splits.iter().map(|split| split.id).collect();
    let options = splits
        .iter()
        .map(|split| format!("{} = {}", split.id, split.label))
        .collect::<Vec<_>>()
        .join("; ");
    let answer = complete(json!({
        "messages": [
            {"role": "system", "content": "Choose one weekly workout split from the given options. Return its ID in the split field."},
            {"role": "user", "content": format!("{requirements}. Options: {options}.")}
        ],
        "response_format": {
            "type": "json_object",
            "schema": {"type": "object", "properties": {"split": {"type": "string", "enum": ids}},
                       "required": ["split"], "additionalProperties": false}
        },
        "temperature": 0,
        "max_tokens": 64
    }))?;
    #[derive(Deserialize)]
    struct Selection {
        split: String,
    }
    Ok(serde_json::from_str::<Selection>(&answer)?.split)
}

pub(crate) fn replacement_name(prompt: &str, allowed_ids: &[&str]) -> io::Result<String> {
    #[derive(Deserialize)]
    struct Candidate {
        name: String,
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Reply {
        Error { error: String },
        Options { workout: Vec<Candidate> },
    }

    let answer = complete(json!({
        "messages": [{"role": "user", "content": prompt}],
        "response_format": {
            "type": "json_object",
            "schema": {
                "type": "object",
                "properties": {"workout": {
                    "type": "array", "minItems": 1, "maxItems": 3,
                    "items": {"type": "object", "properties": {"name": {"type": "string", "enum": allowed_ids}},
                              "required": ["name"], "additionalProperties": false}
                }},
                "required": ["workout"], "additionalProperties": false
            }
        },
        "temperature": 0.3,
        "max_tokens": 512
    }))?;

    let options = match serde_json::from_str(&answer).map_err(|error| {
        if error.is_eof() {
            io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "The model returned an incomplete replacement. Try Replace again.",
            )
        } else {
            error.into()
        }
    })? {
        Reply::Options { workout } => workout,
        Reply::Error { error } => return Err(io::Error::other(error)),
    };
    options
        .iter()
        .map(|option| option.name.trim())
        .find(|name| allowed_ids.contains(name))
        .map(str::to_owned)
        .ok_or_else(|| io::Error::other("No different exercise found. Try Replace again."))
}

pub(crate) fn generate_day(name: &str, prompt: &str) -> io::Result<PlannedDay> {
    let answer = complete(json!({
        "messages": [{ "role": "user", "content": prompt }],
        "temperature": 0,
        "max_tokens": 512
    }))?;
    let exercises = match serde_json::from_str(&answer)? {
        ModelResponse::Plan { workout } => workout,
        ModelResponse::Error { error } => return Err(io::Error::other(error)),
    };
    if exercises.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "The model returned a workout without exercises",
        ));
    }

    let exercises = exercises
        .into_iter()
        .map(GeneratedExercise::into_planned_exercise)
        .collect::<io::Result<Vec<_>>>()?;
    Ok(PlannedDay::new(name.into(), exercises))
}

fn exercise_array_schema() -> Value {
    json!({
        "type": "array", "minItems": 1, "maxItems": 8,
        "items": {"type": "object",
                  "properties": {"name": {"type": "string"}, "sets": {"type": "integer"},
                                 "reps": {"type": "string", "description": "A number or a range like 8-12"}},
                  "required": ["name", "sets", "reps"], "additionalProperties": false}
    })
}

pub(crate) fn generate_week(
    prompt: &str,
    sessions: &[&str],
    count: usize,
) -> io::Result<Vec<PlannedDay>> {
    let mut exercises = exercise_array_schema();
    exercises["items"]["properties"]["exercise_id"] = json!({"type": "string"});
    exercises["items"]["properties"]
        .as_object_mut()
        .expect("exercise schema")
        .remove("name");
    exercises["items"]["required"] = json!(["exercise_id", "sets", "reps"]);
    exercises["minItems"] = json!(count);
    exercises["maxItems"] = json!(count);
    let answer = complete(json!({
        "messages": [{"role": "user", "content": prompt}],
        "response_format": {"type": "json_object", "schema": {
            "type": "object", "properties": {"days": {
                "type": "array", "minItems": sessions.len(), "maxItems": sessions.len(),
                "items": {"type": "object", "properties": {"workout": exercises},
                          "required": ["workout"], "additionalProperties": false}
            }},
            "required": ["days"], "additionalProperties": false
        }},
        "temperature": 0.4,
        "max_tokens": 8192
    }))?;
    #[derive(Deserialize)]
    struct Week {
        days: Vec<Session>,
    }
    #[derive(Deserialize)]
    struct Session {
        workout: Vec<GeneratedExercise>,
    }

    let week: Week = serde_json::from_str(&answer)?;
    if week.days.len() != sessions.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Gemini returned the wrong number of days.",
        ));
    }
    week.days
        .into_iter()
        .zip(sessions)
        .enumerate()
        .map(|(index, (day, focus))| {
            let name = format!("{} — {focus}", index + 1);
            let exercises = day
                .workout
                .into_iter()
                .map(GeneratedExercise::into_planned_exercise)
                .collect::<io::Result<Vec<_>>>()?;
            Ok(PlannedDay::new(name, exercises))
        })
        .collect()
}

impl GeneratedExercise {
    fn into_planned_exercise(self) -> io::Result<PlannedExercise> {
        let (min, max) = self
            .reps
            .split_once('-')
            .unwrap_or((&self.reps, &self.reps));
        let parse_reps = |value: &str| {
            value
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|&reps| reps > 0)
                .ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Invalid repetition range: {}", self.reps),
                    )
                })
        };
        let min = parse_reps(min)?;
        let max = parse_reps(max)?;
        PlannedExercise::new(self.name, min, max, self.sets)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }
}
