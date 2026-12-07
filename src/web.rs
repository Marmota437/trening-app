use crate::{
    USERS_FILE, WORKOUT_PLAN_FILE, create_demo_profiles,
    plan_request::{PlanRequest, available_splits},
    storage,
    workout_plan::{PlannedDay, WorkoutPlan},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, Read};
use tiny_http::{Header, Method, Request, Response, Server};

pub(crate) fn serve() -> io::Result<()> {
    let server = Server::http("127.0.0.1:3000").map_err(io::Error::other)?;
    if storage::load_users(USERS_FILE)?.is_empty() {
        create_demo_profiles()?;
    }
    println!("Workout planner: http://127.0.0.1:3000");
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
            let result = route(&mut request, &mut pending, &mut next_id);
            let (status, body) = match result {
                Ok(value) => (200, value),
                Err(error) => {
                    let status = match error.kind() {
                        io::ErrorKind::InvalidInput | io::ErrorKind::InvalidData => 400,
                        io::ErrorKind::NotFound => 404,
                        _ => 500,
                    };
                    (status, json!({"error": error.to_string()}))
                }
            };
            respond(status, "application/json", body.to_string())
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
    pending: &mut Option<(u64, Vec<PlannedDay>)>,
    next_id: &mut u64,
) -> io::Result<Value> {
    match (request.method(), request.url()) {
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
        (&Method::Post, "/api/draft") => {
            let plan_request: PlanRequest = read_json(request)?;
            let days = plan_request.generate()?;
            let draft_id = *next_id;
            *next_id += 1;
            let response = json!({"id": draft_id, "days": days});
            *pending = Some((draft_id, days));
            Ok(response)
        }
        (&Method::Post, "/api/save") => {
            #[derive(Deserialize)]
            struct SaveRequest {
                draft_id: u64,
                user_id: u32,
            }
            let data: SaveRequest = read_json(request)?;
            let (_, days) = pending
                .as_ref()
                .filter(|(id, _)| *id == data.draft_id)
                .ok_or_else(|| invalid("This draft expired. Generate a new plan."))?;
            let users = storage::load_users(USERS_FILE)?;
            let user = users
                .iter()
                .find(|user| user.id() == data.user_id)
                .ok_or_else(|| invalid("Unknown user ID"))?;
            let plan = WorkoutPlan::new(user.id(), "AI workout".into(), days.clone());
            storage::save_to_file_workout_plan(&plan, WORKOUT_PLAN_FILE)?;
            *pending = None;
            Ok(json!({"message": format!("Saved workout plan for {}.", user.name())}))
        }
        _ => Err(io::Error::new(io::ErrorKind::NotFound, "Route not found")),
    }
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
    Ok(serde_json::from_slice(&body)?)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
