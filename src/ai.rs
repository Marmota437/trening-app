use crate::plan_request::Split;
use crate::workout_plan::{PlannedDay, PlannedExercise};
use serde::Deserialize;
use serde_json::json;
use std::{io, process::Command};

const MODEL_URL: &str = "http://127.0.0.1:8080/v1/chat/completions";

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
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
    name: String,
    sets: u8,
    reps: String,
}

fn complete(request: serde_json::Value) -> io::Result<String> {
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
    response
        .choices
        .into_iter()
        .next()
        .map(|choice| choice.message.content)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Empty model response"))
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
            "schema": {"type": "object", "properties": {"split": {"enum": ids}},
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
