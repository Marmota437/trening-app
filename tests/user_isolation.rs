#![cfg(unix)]

use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
mod common;
use common::TestDirectory;

struct Server {
    process: Child,
    url: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

impl Server {
    fn start(dir: &Path) -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_trening-app"))
            .arg("serve")
            .current_dir(dir)
            .env("WORKOUT_PORT", "0")
            .env("AI_PROVIDER", "local")
            .env("PATH", dir)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let line = BufReader::new(process.stdout.take().unwrap())
            .lines()
            .next()
            .unwrap()
            .unwrap();
        let url = line.strip_prefix("Workout planner: ").unwrap().to_owned();
        Self { process, url }
    }

    fn request(&self, user: &Path, method: &str, path: &str, data: Value, expected: u16) -> Value {
        let mut curl = Command::new("curl");
        curl.args([
            "-sS",
            "--noproxy",
            "*",
            "--max-time",
            "15",
            "-X",
            method,
            "-b",
        ])
        .arg(user)
        .arg("-c")
        .arg(user)
        .args(["-w", "\n%{http_code}"])
        .arg(format!("{}/api/{path}", self.url));
        if !data.is_null() {
            curl.args([
                "-H",
                "Content-Type: application/json",
                "-d",
                &data.to_string(),
            ]);
        }
        let output = curl.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let response = String::from_utf8(output.stdout).unwrap();
        let (body, status) = response.rsplit_once('\n').unwrap();
        assert_eq!(status, expected.to_string(), "{method} {path}: {body}");
        serde_json::from_str(body).unwrap()
    }

    fn account(&self, dir: &Path, name: &str) -> PathBuf {
        let cookies = dir.join(name);
        let email = format!("{name}@example.org");
        self.request(
            &cookies,
            "POST",
            "register",
            json!({"name":name,"email":email,"password":"Example123"}),
            201,
        );
        self.request(
            &cookies,
            "POST",
            "login",
            json!({"email":email,"password":"Example123"}),
            200,
        );
        cookies
    }
}

#[test]
fn plans_and_drafts_are_private_across_accounts() {
    let directory = TestDirectory::new();
    let dir = &directory.0;
    // Only the server sees the fake model client. The test uses real HTTP and cookie jars.
    let model = dir.join("curl");
    let workout = json!({"workout":[{"name":"Pushups","sets":3,"reps":"8-12"}]});
    let reply = json!({"choices":[{"message":{"content":workout.to_string()}}]});
    fs::write(&model, format!("#!/bin/sh\necho '{reply}'\n")).unwrap();
    fs::set_permissions(&model, fs::Permissions::from_mode(0o700)).unwrap();

    let server = Server::start(dir);
    let jan = server.account(dir, "Jan");
    let ola = server.account(dir, "Ola");
    let settings = json!({"days":1,"experience":"beginner","goal":"strength","split":"full_body",
        "exercises_per_day":1,"session_minutes":30,"equipment":["Bodyweight"]});
    let first = server.request(&jan, "POST", "draft", settings.clone(), 200);
    let second = server.request(&ola, "POST", "draft", settings, 200);
    assert_eq!(first["changes"], json!([]));
    let save = json!({"draft_id":first["id"]});
    server.request(&ola, "POST", "save", save.clone(), 400);
    let mut slot = json!({"draft_id":first["id"],"day_index":0,"exercise_index":0});
    server.request(&ola, "POST", "options", slot.clone(), 400);
    let options = server.request(&jan, "POST", "options", slot.clone(), 200);
    slot["exercise_id"] = options[0]["id"].clone();
    server.request(&ola, "POST", "replace", slot.clone(), 400);
    let changed = server.request(&jan, "POST", "replace", slot, 200);
    let saved = server.request(&jan, "POST", "save", save, 200);
    let id = saved["id"].as_i64().unwrap();
    let open = json!({"plan_id":id});
    let delete = format!("plans/{id}");
    assert_eq!(
        server.request(&ola, "GET", "plans", Value::Null, 200),
        json!([])
    );
    server.request(&ola, "POST", "open", open.clone(), 404);
    server.request(&ola, "DELETE", &delete, Value::Null, 404);
    server.request(&ola, "POST", "save", json!({"draft_id":second["id"]}), 200);
    drop(server);

    let server = Server::start(dir);
    let reopened = server.request(&jan, "POST", "open", open.clone(), 200);
    assert_eq!(reopened["changes"], changed["changes"]);
    assert_eq!(reopened["days"][0], changed["day"]);
    let update = json!({"draft_id":reopened["id"]});
    assert_eq!(server.request(&jan, "POST", "save", update, 200)["id"], id);
    let draft = server.request(&jan, "POST", "open", open.clone(), 200);
    server.request(&jan, "DELETE", &delete, Value::Null, 200);
    server.request(&jan, "POST", "save", json!({"draft_id":draft["id"]}), 400);
    server.request(&jan, "POST", "open", open, 404);
    assert_eq!(
        server.request(&jan, "GET", "plans", Value::Null, 200),
        json!([])
    );
    assert_eq!(
        server
            .request(&ola, "GET", "plans", Value::Null, 200)
            .as_array()
            .unwrap()
            .len(),
        1
    );
    server.request(&jan, "POST", "logout", Value::Null, 200);
    server.request(&jan, "DELETE", &delete, Value::Null, 401);
    server.request(&jan, "GET", "plans", Value::Null, 401);
}
