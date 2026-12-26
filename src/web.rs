use crate::{
    USERS_FILE, WORKOUT_PLAN_FILE,
    auth::{RegistrationError, register_user},
    create_demo_profiles,
    plan_request::{PlanEditor, PlanRequest, available_splits},
    storage,
    workout_plan::{PlannedDay, WorkoutPlan},
};
use rusqlite::Connection;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, Read};
use tiny_http::{Header, Method, Request, Response, Server};

struct Draft {
    id: u64,
    days: Vec<PlannedDay>,
    editor: PlanEditor,
    owner: Option<u32>,
}

impl Draft {
    fn preview(&self) -> Value {
        json!({"id": self.id, "days": self.days, "changes": self.editor.changes, "owner": self.owner})
    }
}

pub(crate) fn serve() -> io::Result<()> {
    let conn = rusqlite::Connection::open("trening.sqlite3").map_err(io::Error::other)?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .map_err(io::Error::other)?;

    crate::db::create_tables(&conn).map_err(io::Error::other)?;

    let port = std::env::var("WORKOUT_PORT").unwrap_or_else(|_| "3000".into());
    let port: u16 = port.parse().map_err(|_| invalid("Invalid WORKOUT_PORT"))?;
    let server = Server::http(("127.0.0.1", port)).map_err(io::Error::other)?;
    if storage::load_users(USERS_FILE)?.is_empty() {
        create_demo_profiles()?;
    }
    println!("Workout planner: http://{}", server.server_addr());
    let mut pending = None;
    let mut next_id = 1;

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
                _ => {
                    route(&mut request, &mut pending, &mut next_id, &conn).map(|body| (body, None))
                }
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

            let response = respond(status, "application/json", body.to_string());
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
    pending: &mut Option<Draft>,
    next_id: &mut u64,
    conn: &rusqlite::Connection,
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
        (&Method::Get, "/api/users") => {
            let users = storage::load_users(USERS_FILE)?;
            Ok(json!(
                users
                    .iter()
                    .map(|user| json!({"id": user.id(), "name": user.name()}))
                    .collect::<Vec<_>>()
            ))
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
            let plans = storage::load_from_file_workout_plan(WORKOUT_PLAN_FILE)?;
            let users = storage::load_users(USERS_FILE)?;
            Ok(json!(
                plans
                    .iter()
                    .filter_map(|plan| {
                        let editor = plan.editor.as_ref()?;
                        let user = users.iter().find(|user| user.id() == plan.user_id())?;
                        Some(json!({"id": editor.id, "name": plan.name(), "user": user.name()}))
                    })
                    .collect::<Vec<_>>()
            ))
        }
        (&Method::Post, "/api/open") => {
            #[derive(Deserialize)]
            struct OpenPlan {
                plan_id: u64,
            }
            let data: OpenPlan = read_json(request)?;
            let plans = storage::load_from_file_workout_plan(WORKOUT_PLAN_FILE)?;
            let plan = plans
                .iter()
                .find(|plan| {
                    plan.editor
                        .as_ref()
                        .is_some_and(|editor| editor.id == data.plan_id)
                })
                .ok_or_else(|| invalid("Saved catalog plan not found."))?;
            let editor = plan
                .editor
                .clone()
                .ok_or_else(|| invalid("Saved catalog plan not found."))?;
            let draft = Draft {
                id: *next_id,
                days: plan.days().to_vec(),
                editor,
                owner: Some(plan.user_id()),
            };
            *next_id += 1;
            let response = draft.preview();
            *pending = Some(draft);
            Ok(response)
        }
        (&Method::Post, "/api/draft") => {
            let plan_request: PlanRequest = read_json(request)?;
            let days = plan_request.generate()?;
            let draft = Draft {
                id: *next_id,
                days,
                editor: PlanEditor {
                    id: 0,
                    settings: plan_request,
                    changes: Vec::new(),
                },
                owner: None,
            };
            *next_id += 1;
            let response = draft.preview();
            *pending = Some(draft);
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
            let data: ExerciseSlot = read_json(request)?;
            let draft = pending
                .as_mut()
                .filter(|draft| draft.id == data.draft_id)
                .ok_or_else(|| invalid("This draft expired. Generate or reopen a plan."))?;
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
                user_id: u32,
            }
            let data: SaveRequest = read_json(request)?;
            let draft = pending
                .as_ref()
                .filter(|draft| draft.id == data.draft_id)
                .ok_or_else(|| invalid("This draft expired. Generate or reopen a plan."))?;
            let users = storage::load_users(USERS_FILE)?;
            let user = users
                .iter()
                .find(|user| user.id() == draft.owner.unwrap_or(data.user_id))
                .ok_or_else(|| invalid("Unknown user ID"))?;
            let mut editor = draft.editor.clone();
            if draft.owner.is_none() {
                let plans = storage::load_from_file_workout_plan(WORKOUT_PLAN_FILE)?;
                editor.id = plans
                    .iter()
                    .filter_map(|plan| plan.editor.as_ref().map(|editor| editor.id))
                    .max()
                    .unwrap_or_default()
                    + 1;
            }
            let mut plan = WorkoutPlan::new(user.id(), "AI workout".into(), draft.days.clone());
            plan.editor = Some(editor);
            storage::save_to_file_workout_plan(&plan, WORKOUT_PLAN_FILE)?;
            *pending = None;
            Ok(json!({"message": format!("Saved workout plan for {}.", user.name())}))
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

fn login(request: &mut Request, conn: &rusqlite::Connection) -> io::Result<(Value, Header)> {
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

fn logout(request: &Request, conn: &rusqlite::Connection) -> io::Result<(Value, Header)> {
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

fn require_user_id(request: &Request, conn: &rusqlite::Connection) -> io::Result<i64> {
    let unauthorized = || io::Error::new(io::ErrorKind::PermissionDenied, "Unauthorized");

    let token = session_token(request).ok_or_else(unauthorized)?;

    let id = crate::auth::validate_session(conn, token)
        .map_err(|_| io::Error::other("Could not validate session"))?
        .ok_or_else(unauthorized)?;
    Ok(id)
}
