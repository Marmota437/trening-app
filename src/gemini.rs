use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Write},
    process::{Command, Stdio},
};

const DEFAULT_MODEL: &str = "gemini-3.8-flash";

#[derive(Deserialize)]
struct Response {
    #[serde(default)]
    candidates: Vec<Candidate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    finish_reason: Option<String>,
    content: Option<Content>,
}

#[derive(Deserialize)]
struct Content {
    parts: Vec<Part>,
}

#[derive(Deserialize)]
struct Part {
    text: Option<String>,
    #[serde(default)]
    thought: bool,
}

fn api_key() -> io::Result<String> {
    let names = ["GEMINI_API_KEY", "MY_API_KEY"];
    if let Some(key) = names.iter().find_map(|name| env::var(name).ok()) {
        return Ok(key);
    }

    match fs::read_to_string(".env") {
        Ok(contents) => {
            for name in names {
                if let Some(key) = contents.lines().find_map(|line| {
                    let line = line.trim_start();
                    let assignment = line.strip_prefix("export ").unwrap_or(line);
                    let (variable, value) = assignment.split_once('=')?;
                    (variable.trim() == name).then(|| {
                        value
                            .split_whitespace()
                            .next()
                            .unwrap_or_default()
                            .trim_matches(['\'', '"'])
                            .to_owned()
                    })
                }) {
                    return Ok(key);
                }
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        "Set GEMINI_API_KEY or add it to .env.",
    ))
}

pub(crate) fn complete(request: &Value, schema: Value) -> io::Result<String> {
    let key = api_key()?;
    if key.is_empty()
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid GEMINI_API_KEY.",
        ));
    }

    let model = env::var("GEMINI_MODEL").unwrap_or_else(|_| DEFAULT_MODEL.into());
    if !model.starts_with("gemini-")
        || !model
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-._".contains(&byte))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid GEMINI_MODEL.",
        ));
    }

    let mut body = json!({
        "contents": [],
        "generationConfig": {
            "responseMimeType": "application/json",
            "responseJsonSchema": schema,
            "temperature": request["temperature"],
            "maxOutputTokens": request["max_tokens"].as_u64().unwrap_or(512).max(2048)
        }
    });
    if let Some(messages) = request["messages"].as_array() {
        for message in messages {
            let parts = json!([{"text": message["content"]}]);
            if message["role"] == "system" {
                body["systemInstruction"] = json!({"parts": parts});
            } else if let Some(contents) = body["contents"].as_array_mut() {
                contents.push(json!({"role": "user", "parts": parts}));
            }
        }
    }

    let url =
        format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:generateContent");
    let body = body.to_string();
    let (mut response_body, mut status) = send_request(&url, &key, &body)?;
    for delay in [1, 2] {
        if status != "503" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(delay));
        (response_body, status) = send_request(&url, &key, &body)?;
    }

    match status.as_str() {
        "200" => {}
        "503" => {
            return Err(io::Error::other(format!(
                "Gemini model {model} is temporarily unavailable (HTTP 503). Try again in a moment."
            )));
        }
        "429" => {
            return Err(io::Error::other(
                "Gemini quota or rate limit reached. Try again later.",
            ));
        }
        "401" | "403" => {
            return Err(io::Error::other(
                "Gemini denied access. Check the API key and project settings.",
            ));
        }
        _ => {
            return Err(io::Error::other(format!(
                "Gemini API returned HTTP {status}. Check the model and project settings."
            )));
        }
    }

    let response: Response = serde_json::from_str(&response_body)?;
    let candidate = response.candidates.into_iter().next().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "Gemini returned no candidate.")
    })?;
    if candidate.finish_reason.as_deref() == Some("MAX_TOKENS") {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Gemini reached its output limit.",
        ));
    }
    let text: String = candidate
        .content
        .into_iter()
        .flat_map(|content| content.parts)
        .filter(|part| !part.thought)
        .filter_map(|part| part.text)
        .collect();
    if text.trim().is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Gemini returned no text.",
        ));
    }
    Ok(text)
}

fn send_request(url: &str, key: &str, body: &str) -> io::Result<(String, String)> {
    let mut curl = Command::new("curl")
        .args([
            "-q",
            "--silent",
            "--show-error",
            "--max-time",
            "120",
            "--header",
            "Content-Type: application/json",
            "--header",
            "@-",
            "--data-binary",
            body,
            "--write-out",
            "\n%{http_code}",
            url,
        ])
        .env_remove("GEMINI_API_KEY")
        .env_remove("MY_API_KEY")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let header_result = writeln!(
        curl.stdin
            .take()
            .ok_or_else(|| io::Error::other("Could not send Gemini credentials."))?,
        "x-goog-api-key: {key}"
    );
    let output = curl.wait_with_output()?;
    if output.status.code() == Some(28) {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "Gemini did not respond within 120 seconds. Try again.",
        ));
    }
    if !output.status.success() {
        return Err(io::Error::other("Could not reach the Gemini API."));
    }
    header_result?;

    let raw = String::from_utf8_lossy(&output.stdout);
    let (body, status) = raw
        .rsplit_once('\n')
        .ok_or_else(|| io::Error::other("Missing Gemini HTTP status."))?;
    Ok((body.to_owned(), status.to_owned()))
}
