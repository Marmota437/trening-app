use rusqlite::{Connection, OptionalExtension, Result, params};

pub(crate) fn create_tables(conn: &Connection) -> Result<()> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS users (
            id   INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            email TEXT NOT NULL UNIQUE,
            pass_hash TEXT NOT NULL
        )",
        (), // empty list of parameters.
    )?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS sessions (
            token_hash TEXT PRIMARY KEY,
            user_id INTEGER NOT NULL,
            expires_at INTEGER NOT NULL,

            FOREIGN KEY (user_id)
                REFERENCES users(id)
                ON DELETE CASCADE
        )",
        (), // empty list of parameters.
    )?;
    conn.execute(
        "CREATE TABLE IF NOT EXISTS workout_plans (
            id INTEGER PRIMARY KEY,
            user_id INTEGER NOT NULL,
            name TEXT NOT NULL,
            plan_json TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,

            FOREIGN KEY (user_id)
                REFERENCES users(id)
                ON DELETE CASCADE
        )",
        (), // empty list of parameters.
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_sessions_user_id 
            ON sessions(user_id);
        ",
        (), // empty list of parameters.
    )?;
    conn.execute(
        "CREATE INDEX IF NOT EXISTS idx_workout_plans_user_id 
            ON workout_plans(user_id);
        ",
        (), // empty list of parameters.
    )?;
    Ok(())
}

pub(crate) fn insert_user(
    conn: &Connection,
    name: &str,
    email: &str,
    pass_hash: &str,
) -> Result<i64> {
    conn.query_row(
        "INSERT INTO users (name, email, pass_hash) VALUES (?1, ?2, ?3) RETURNING id",
        params![name, email, pass_hash],
        |row| row.get(0),
    )
}

pub(crate) fn get_password_hash(conn: &Connection, email: &str) -> Result<Option<String>> {
    conn.query_row(
        "SELECT pass_hash FROM users WHERE email = ?1",
        params![email],
        |row| row.get(0),
    )
    .optional()
}

pub(crate) fn get_user_credentials(
    conn: &Connection,
    email: &str,
) -> Result<Option<(i64, String)>> {
    conn.query_row(
        "SELECT id, pass_hash FROM users WHERE email = ?1",
        params![email],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

pub(crate) fn insert_session(
    conn: &Connection,
    token_hash: &str,
    user_id: i64,
    expires_at: i64,
) -> Result<()> {
    conn.execute(
        "INSERT INTO sessions (token_hash, user_id, expires_at) VALUES (?1, ?2, ?3)",
        params![token_hash, user_id, expires_at],
    )?;
    Ok(())
}

pub(crate) fn get_user_by_id(conn: &Connection, id: i64) -> Result<Option<(String, String)>> {
    conn.query_row(
        "SELECT name, email FROM users WHERE id = ?1",
        params![id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

pub(crate) fn get_session_user_id(conn: &Connection, token_hash: &str) -> Result<Option<i64>> {
    conn.query_row(
        "SELECT user_id FROM sessions WHERE token_hash = ?1 AND expires_at > ?2",
        params![token_hash, chrono::Utc::now().timestamp()],
        |row| row.get(0),
    )
    .optional()
}

pub(crate) fn delete_session(conn: &Connection, token_hash: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM sessions WHERE token_hash = ?1",
        params![token_hash],
    )?;
    Ok(())
}
