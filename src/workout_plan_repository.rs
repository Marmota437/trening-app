use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct PlanSummary {
    pub id: i64,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
}
pub(crate) struct StoredPlan {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub plan_json: String,
    pub created_at: i64,
    pub updated_at: i64,
}

pub(crate) fn insert_plan(
    conn: &Connection,
    user_id: i64,
    name: &str,
    plan_json: &str,
) -> Result<i64> {
    conn.query_row(
        "INSERT INTO workout_plans (user_id, name, plan_json, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5) RETURNING id",
        params![user_id, name, plan_json, chrono::Utc::now().timestamp(), chrono::Utc::now().timestamp()],
       |row| row.get(0)
    )
}
pub(crate) fn get_user_plans(conn: &Connection, user_id: i64) -> Result<Vec<PlanSummary>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, created_at, updated_at
            FROM workout_plans
            WHERE user_id = ?1
            ORDER BY updated_at DESC, id DESC",
    )?;
    let rows = stmt.query_map(params![user_id], |row| {
        Ok(PlanSummary {
            id: row.get(0)?,
            name: row.get(1)?,
            created_at: row.get(2)?,
            updated_at: row.get(3)?,
        })
    })?;
    rows.collect()
}

pub(crate) fn get_plan_by_id(
    conn: &Connection,
    user_id: i64,
    plan_id: i64,
) -> Result<Option<StoredPlan>> {
    conn.query_row(
        "SELECT id, user_id, name, plan_json,
            created_at, updated_at
            FROM workout_plans
            WHERE id = ?1 AND user_id = ?2",
        params![plan_id, user_id],
        |row| {
            Ok(StoredPlan {
                id: row.get(0)?,
                user_id: row.get(1)?,
                name: row.get(2)?,
                plan_json: row.get(3)?,
                created_at: row.get(4)?,
                updated_at: row.get(5)?,
            })
        },
    )
    .optional()
}

pub(crate) fn update_plan(
    conn: &Connection,
    user_id: i64,
    plan_id: i64,
    name: &str,
    plan_json: &str,
) -> Result<bool> {
    let affected_rows = conn.execute(
        "UPDATE workout_plans
            SET name = ?1,
            plan_json = ?2,
            updated_at = ?3
            WHERE id = ?4 AND user_id = ?5",
        params![
            name,
            plan_json,
            chrono::Utc::now().timestamp(),
            plan_id,
            user_id
        ],
    )?;
    Ok(affected_rows > 0)
}

pub(crate) fn delete_plan(conn: &Connection, user_id: i64, plan_id: i64) -> Result<bool> {
    let affected_rows = conn.execute(
        "DELETE FROM workout_plans
            WHERE id = ?1 AND user_id = ?2",
        params![plan_id, user_id],
    )?;
    Ok(affected_rows > 0)
}
