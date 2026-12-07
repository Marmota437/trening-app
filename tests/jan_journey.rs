#![cfg(unix)]

use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!(
            "trening-app-jan-{}-{timestamp}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn jan_approves_a_generated_plan_and_sees_it_after_restart() {
    let directory = TestDirectory::new();
    let path = &directory.0;
    let users = json!([
        {
            "id": 7,
            "name": "Jan Kowalski",
            "email": "jan@example.com",
            "height_cm": 180.0,
            "weight_history": [{ "date": "2026-01-02", "weight_kg": 79.5 }]
        },
        {
            "id": 8,
            "name": "Ola Test",
            "email": "ola@example.com",
            "height_cm": 168.0,
            "weight_history": []
        }
    ]);
    fs::write(path.join("users.json"), users.to_string()).unwrap();

    let model_response = json!({
        "workout": [
            {"name": "Goblet squat", "sets": 3, "reps": "8-12"},
            {"name": "Dumbbell row", "sets": 2, "reps": "10"}
        ]
    });
    let chat_response = json!({
        "choices": [{"message": {"content": model_response.to_string()}}]
    });
    fs::write(path.join("response.json"), chat_response.to_string()).unwrap();

    // Replace the HTTP client for this run so the test needs no live model.
    let curl = path.join("curl");
    fs::write(
        &curl,
        r#"#!/bin/sh
set -eu
while [ "$1" != "--data-binary" ]; do shift; done
printf '%s\n' "$2" >> requests.jsonl
[ "$3" = "http://127.0.0.1:8080/v1/chat/completions" ]
cat response.json
"#,
    )
    .unwrap();
    fs::set_permissions(curl, fs::Permissions::from_mode(0o700)).unwrap();
    let search_path = env::join_paths(
        std::iter::once(path.clone())
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
    )
    .unwrap();

    let prompt = "I want four full-body workouts with dumbbells and a bench.";
    let app = || {
        let mut command = Command::new(env!("CARGO_BIN_EXE_trening-app"));
        command.current_dir(path).env("PATH", &search_path);
        command
    };
    for approval in ["\n", "7\n"] {
        let mut process = app()
            .args(["plan", "--days", "4", prompt])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        process
            .stdin
            .take()
            .unwrap()
            .write_all(approval.as_bytes())
            .unwrap();
        let output = process.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains("Goblet squat — 3 × 8–12"), "{stdout}");
        if approval.trim().is_empty() {
            assert!(!path.join("workout_plans.json").exists());
        } else {
            assert!(stdout.contains("Saved workout plan for Jan Kowalski."));
        }
    }

    let requests = fs::read_to_string(path.join("requests.jsonl")).unwrap();
    let requests: Vec<Value> = requests
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(requests.len(), 8);
    for (index, request) in requests.iter().enumerate() {
        let day = index % 4 + 1;
        let content = request["messages"][0]["content"].as_str().unwrap();
        assert!(content.contains(prompt), "{content}");
        assert!(
            content.contains(&format!("Generate only day {day} of 4")),
            "{content}"
        );
        assert_eq!(
            content.contains("Goblet squat, Dumbbell row"),
            day > 1,
            "{content}"
        );
        assert!(!content.contains("upper body") && !content.contains("lower body"));
    }

    let saved = fs::read_to_string(path.join("workout_plans.json")).unwrap();
    let plan: Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(plan["user_id"], 7);
    let days = plan["plan"].as_array().unwrap();
    assert_eq!(days.len(), 4);
    for (index, day) in days.iter().enumerate() {
        assert_eq!(day["name"], (index + 1).to_string());
    }
    let exercises = plan["plan"][0]["exercises"].as_array().unwrap();
    assert_eq!(exercises[0]["min_reps"], 8);
    assert_eq!(exercises[0]["max_reps"], 12);
    assert_eq!(exercises[1]["min_reps"], 10);
    assert_eq!(exercises[1]["max_reps"], 10);

    let output = app().output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    let (jan_profile, ola_profile) = stdout.split_once("Ola Test (168 cm)").unwrap();
    assert!(jan_profile.contains("Jan Kowalski (180 cm)"));
    assert!(jan_profile.contains("Latest weight: 79.5 kg"));
    assert!(jan_profile.contains("Goblet squat — 3 × 8–12"));
    assert!(jan_profile.contains("Dumbbell row — 2 × 10–10"));
    assert!(jan_profile.contains("Day 4"));
    assert!(!ola_profile.contains("AI workout"));
    assert_eq!(
        fs::read_to_string(path.join("workout_plans.json")).unwrap(),
        saved
    );
}
