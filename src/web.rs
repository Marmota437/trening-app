use crate::{
    auth::{RegistrationError, register_user},
    plan_request::{PlanEditor, PlanRequest, available_splits},
    workout_plan::PlannedDay,
    workout_plan_repository::{
        delete_plan, get_plan_by_id, get_user_plans, insert_plan, update_plan,
    },
};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{self, Read};
use tiny_http::{Header, Method, Request, Response, Server};

struct Draft {
    id: u64,
    plan_id: Option<i64>,
    name: String,
    days: Vec<PlannedDay>,
    editor: PlanEditor,
}

impl Draft {
    fn preview(&self) -> Value {
        json!({"id": self.id, "plan_id": self.plan_id, "name": self.name, "days": self.days, "changes": self.editor.changes})
    }
}

pub(crate) fn serve() -> io::Result<()> {
    let conn = Connection::open("trening.sqlite3").map_err(io::Error::other)?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(io::Error::other)?;

    crate::db::create_tables(&conn).map_err(io::Error::other)?;

    let port = std::env::var("WORKOUT_PORT").unwrap_or_else(|_| "3000".into());
    let port: u16 = port.parse().map_err(|_| invalid("Invalid WORKOUT_PORT"))?;
    let server = Server::http(("127.0.0.1", port)).map_err(io::Error::other)?;
    println!("Workout planner: http://{}", server.server_addr());
    let mut next_id = 1;

    let mut drafts: HashMap<i64, Draft> = HashMap::new();

    for mut request in server.incoming_requests() {
        let response = if request.method() == &Method::Get && request.url() == "/" {
            respond(
                200,
                "text/html; charset=utf-8",
                include_str!("planner.html").into(),
            )
        } else {
            let success_status = match (request.method(), request.url()) {
                (&Method::Post, "/api/register") => 201,
                _ => 200,
            };
            let result = match (request.method(), request.url()) {
                (&Method::Post, "/api/login") => {
                    login(&mut request, &conn).map(|(body, cookie)| (body, Some(cookie)))
                }
                (&Method::Post, "/api/logout") => {
                    logout(&request, &conn).map(|(body, cookie)| (body, Some(cookie)))
                }
                _ => route(&mut request, &mut next_id, &conn, &mut drafts).map(|body| (body, None)),
            };
            let (status, body, cookie) = match result {
                Ok((value, cookie)) => (success_status, value, cookie),
                Err(error) => {
                    let status = match error.kind() {
                        io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData => 400,
                        io::ErrorKind::NotFound => 404,
                        io::ErrorKind::AlreadyExists => 409,
                        io::ErrorKind::PermissionDenied => 401,
                        _ => 500,
                    };
                    let body = json!({"error": error.to_string()});
                    (status, body, None)
                }
            };

            let response = respond(status, "application/json", body.to_string())
                .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
            match cookie {
                Some(header) => response.with_header(header),
                None => response,
            }
        };
        if let Err(error) = request.respond(response) {
            eprintln!("Response failed: {error}");
        }
    }
    Ok(())
}

fn respond(status: u16, content_type: &str, body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    Response::from_string(body)
        .with_status_code(status)
        .with_header(Header::from_bytes("Content-Type", content_type).expect("valid content type"))
}

fn route(
    request: &mut Request,
    next_id: &mut u64,
    conn: &Connection,
    drafts: &mut HashMap<i64, Draft>,
) -> io::Result<Value> {
    match (request.method(), request.url()) {
        (&Method::Get, "/api/me") => {
            let unauthorized = || io::Error::new(io::ErrorKind::PermissionDenied, "Unauthorized");
            let id = require_user_id(request, conn)?;
            let (name, email) = crate::db::get_user_by_id(conn, id)
                .map_err(|_| io::Error::other("Could not load user"))?
                .ok_or_else(unauthorized)?;
            Ok(json!({ "id": id, "name": name, "email": email }))
        }
        (&Method::Get, url) if url.starts_with("/api/splits/") => {
            let days = url["/api/splits/".len()..]
                .parse()
                .map_err(|_| invalid("Invalid day count"))?;
            let splits = available_splits(days)?;
            Ok(json!(
                splits
                    .iter()
                    .map(|split| json!({"id": split.id, "label": split.label}))
                    .collect::<Vec<_>>()
            ))
        }
        (&Method::Get, "/api/plans") => {
            let user_id = require_user_id(request, conn)?;

            let user_plans = get_user_plans(conn, user_id).map_err(io::Error::other)?;

            Ok(json!(user_plans))
        }
        (&Method::Delete, url) if url.starts_with("/api/plans/") => {
            let user_id = require_user_id(request, conn)?;
            let plan_id = url["/api/plans/".len()..]
                .parse::<i64>()
                .map_err(|_| invalid("Invalid plan ID"))?;
            if !delete_plan(conn, user_id, plan_id).map_err(io::Error::other)? {
                return Err(io::Error::new(io::ErrorKind::NotFound, "Plan not found"));
            }
            if drafts
                .get(&user_id)
                .is_some_and(|draft| draft.plan_id == Some(plan_id))
            {
                drafts.remove(&user_id);
            }
            Ok(json!({"message": "Workout plan deleted."}))
        }
        (&Method::Post, "/api/open") => {
            #[derive(Deserialize)]
            struct OpenPlan {
                plan_id: i64,
            }
            let user_id = require_user_id(request, conn)?;

            let data: OpenPlan = read_json(request)?;

            let plan = get_plan_by_id(conn, user_id, data.plan_id)
                .map_err(io::Error::other)?
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Plan not found"))?;

            #[derive(Deserialize)]
            struct PlanContent {
                days: Vec<PlannedDay>,
                editor: PlanEditor,
            }

            let content: PlanContent =
                serde_json::from_str(&plan.plan_json).map_err(io::Error::other)?;

            let draft = Draft {
                id: *next_id,
                plan_id: Some(plan.id),
                name: plan.name,
                days: content.days,
                editor: content.editor,
            };

            *next_id += 1;

            let response = draft.preview();
            drafts.insert(user_id, draft);

            Ok(response)
        }
        (&Method::Post, "/api/draft") => {
            let user_id = require_user_id(request, conn)?;

            let plan_request: PlanRequest = read_json(request)?;
            let days = plan_request.generate()?;

            let draft = Draft {
                id: *next_id,
                plan_id: None,
                name: "AI workout".to_string(),
                days,
                editor: PlanEditor {
                    id: 0,
                    settings: plan_request,
                    changes: Vec::new(),
                },
            };

            *next_id += 1;

            let response = draft.preview();
            drafts.insert(user_id, draft);

            Ok(response)
        }
        (&Method::Post, "/api/options" | "/api/replace") => {
            #[derive(Deserialize)]
            struct ExerciseSlot {
                draft_id: u64,
                day_index: usize,
                exercise_index: usize,
                exercise_id: Option<String>,
            }
            let user_id = require_user_id(request, conn)?;
            let data: ExerciseSlot = read_json(request)?;

            let draft = drafts
                .get_mut(&user_id)
                .filter(|draft| draft.id == data.draft_id)
                .ok_or_else(|| invalid("Draft not found"))?;

            if request.url() == "/api/options" {
                let day = draft
                    .days
                    .get(data.day_index)
                    .ok_or_else(|| invalid("Unknown day"))?;
                let options = draft.editor.settings.options(day, data.exercise_index)?;
                return Ok(json!(options));
            }
            draft.editor.change_exercise(
                &mut draft.days,
                data.day_index,
                data.exercise_index,
                data.exercise_id.as_deref(),
            )?;
            Ok(json!({"day": draft.days[data.day_index], "changes": draft.editor.changes}))
        }
        (&Method::Post, "/api/save") => {
            #[derive(Deserialize)]
            struct SaveRequest {
                draft_id: u64,
            }
            let user_id = require_user_id(request, conn)?;
            let data: SaveRequest = read_json(request)?;
            let draft = drafts
                .get(&user_id)
                .filter(|draft| draft.id == data.draft_id)
                .ok_or_else(|| invalid("Draft not found"))?;
            let plan_json = serde_json::to_string(&json!({
                "days": draft.days,
                "editor": draft.editor
            }))?;
            let plan_id = match draft.plan_id {
                Some(plan_id) => {
                    let updated = update_plan(conn, user_id, plan_id, &draft.name, &plan_json)
                        .map_err(io::Error::other)?;

                    if !updated {
                        return Err(io::Error::new(io::ErrorKind::NotFound, "Plan not found"));
                    }

                    plan_id
                }
                None => {
                    insert_plan(conn, user_id, &draft.name, &plan_json).map_err(io::Error::other)?
                }
            };

            drafts.remove(&user_id);

            Ok(json!({
                "id": plan_id,
                "message": "Workout plan saved."
            }))
        }
        (&Method::Post, "/api/register") => {
            #[derive(Deserialize)]
            struct RegisterRequest {
                name: String,
                email: String,
                password: String,
            }

            let data: RegisterRequest = read_json(request)?;
            let id =
                register_user(conn, &data.name, &data.email, &data.password).map_err(|error| {
                    match error {
                        RegistrationError::ValidationError(message) => invalid(&message),
                        RegistrationError::EmailAlreadyExists => {
                            io::Error::new(io::ErrorKind::AlreadyExists, "Email already registered")
                        }
                        RegistrationError::HashingError(error) => {
                            eprintln!("Password hashing failed: {error}");
                            io::Error::other("Could not register user")
                        }
                        RegistrationError::DatabaseError(error) => {
                            eprintln!("Could not insert user: {error}");
                            io::Error::other("Could not register user")
                        }
                    }
                })?;
            Ok(json!({"id": id}))
        }
        _ => Err(io::Error::new(io::ErrorKind::NotFound, "Route not found")),
    }
}

fn login(request: &mut Request, conn: &Connection) -> io::Result<(Value, Header)> {
    #[derive(Deserialize)]
    struct LoginRequest {
        email: String,
        password: String,
    }

    let data: LoginRequest = read_json(request)?;

    let user_id =
        crate::auth::authenticate_user(conn, &data.email, &data.password).map_err(|error| {
            eprintln!("Authentication failed: {error}");
            io::Error::other("Could not authenticate user")
        })?;

    let Some(id) = user_id else {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Invalid email or password",
        ));
    };

    let token = crate::auth::create_session(conn, id)?;
    let value = format!(
        "session={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={}",
        crate::auth::SESSION_TTL_SECONDS,
    );
    let cookie = Header::from_bytes("Set-Cookie", value.as_bytes())
        .map_err(|_| io::Error::other("Could not build session cookie"))?;

    Ok((json!({ "id": id }), cookie))
}

fn logout(request: &Request, conn: &Connection) -> io::Result<(Value, Header)> {
    if let Some(token) = session_token(request) {
        crate::auth::invalidate_session(conn, token).map_err(io::Error::other)?;
    }

    let cookie = Header::from_bytes(
        "Set-Cookie",
        "session=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
    )
    .map_err(|_| io::Error::other("Could not clear session cookie"))?;

    Ok((json!({"message": "Logged out"}), cookie))
}

fn read_json<T: serde::de::DeserializeOwned>(request: &mut Request) -> io::Result<T> {
    const LIMIT: u64 = 8192;
    if !request.headers().iter().any(|header| {
        header.field.equiv("Content-Type") && header.value.as_str() == "application/json"
    }) {
        return Err(invalid("Expected an application/json request"));
    }
    let mut body = Vec::new();
    request.as_reader().take(LIMIT + 1).read_to_end(&mut body)?;
    if body.len() as u64 > LIMIT {
        return Err(invalid("Request is too large"));
    }
    serde_json::from_slice(&body).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn session_token(request: &Request) -> Option<&str> {
    let cookie = request
        .headers()
        .iter()
        .find(|header| header.field.equiv("Cookie"))?
        .value
        .as_str();
    cookie.split(';').find_map(|part| {
        let (name, value) = part.trim().split_once('=')?;
        (name == "session").then_some(value)
    })
}

fn require_user_id(request: &Request, conn: &Connection) -> io::Result<i64> {
    let unauthorized = || io::Error::new(io::ErrorKind::PermissionDenied, "Unauthorized");

    let token = session_token(request).ok_or_else(unauthorized)?;

    let id = crate::auth::validate_session(conn, token)
        .map_err(|_| io::Error::other("Could not validate session"))?
        .ok_or_else(unauthorized)?;
    Ok(id)
}
