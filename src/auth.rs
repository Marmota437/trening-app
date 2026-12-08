use argon2::{
    Argon2, password_hash::{self, PasswordHasher, PasswordVerifier, phc::PasswordHash}
};

#[derive(Debug)]
pub(crate) enum RegistrationError {
    ValidationError(String),
    EmailAlreadyExists,
    HashingError(argon2::password_hash::Error),
    DatabaseError(rusqlite::Error),
}

pub (crate) fn password_rules(password: &str) -> Result<(), String> {
    if password.len() < 8 {
        return Err("Password must be at least 8 characters long".to_string());
    }
    if !password.chars().any(|c| c.is_uppercase()) {
        return Err("Password must contain at least one uppercase letter".to_string());
    }
    if !password.chars().any(|c| c.is_lowercase()) {
        return Err("Password must contain at least one lowercase letter".to_string());
    }
    if !password.chars().any(|c| c.is_digit(10)) {
        return Err("Password must contain at least one digit".to_string());
    }
    Ok(())
}

pub (crate) fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let argon2 = Argon2::default();
    let password_hash = argon2.hash_password(password.as_bytes())?.to_string();
    Ok(password_hash)
}

pub (crate) fn verify_password(password: &str, password_hash: &str) -> Result<bool, argon2::password_hash::Error> {
    let parsed_hash = PasswordHash::new(password_hash)?;
    let argon2 = Argon2::default();
    match argon2.verify_password(password.as_bytes(), &parsed_hash) {
        Ok(_) => Ok(true),
        Err(argon2::password_hash::Error::PasswordInvalid) => Ok(false),
        Err(e) => Err(e),
    }
}

pub (crate) fn validate_email(email: &str) -> Result<(), String> {
    let email_regex = regex::Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").unwrap();
    if email_regex.is_match(email) {
        Ok(())
    } else {
        Err("Invalid email format".to_string())
    }
}

pub (crate) fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("Name cannot be empty".to_string());
    }
    if name.len() > 50 {
        return Err("Name cannot be longer than 50 characters".to_string());
    }
    Ok(())
}

pub (crate) fn validate_password(password: &str) -> Result<(), String> {
    password_rules(password)
}

pub (crate) fn validate_user_input(name: &str, email: &str, password: &str) -> Result<(), String> {
    validate_name(name)?;
    validate_email(email)?;
    validate_password(password)?;
    Ok(())
}

pub (crate) fn register_user(conn: &rusqlite::Connection, name: &str, email: &str, password: &str) -> Result<i64, RegistrationError> {
    let email = email.trim().to_lowercase();
    validate_user_input(name, &email, password).map_err(RegistrationError::ValidationError)?;

    let password_hash = hash_password(password).map_err(RegistrationError::HashingError)?;

    crate::db::insert_user(conn, name, &email, &password_hash).map_err(|e| {
        if let rusqlite::Error::SqliteFailure(ref err, _) = e {
            if err.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE {
                return RegistrationError::EmailAlreadyExists;
            }
        }
        RegistrationError::DatabaseError(e)
    })
}

pub (crate) fn authenticate_user(conn: &rusqlite::Connection, email: &str, password: &str) -> Result<Option<i64>, String> {
    let email = email.trim().to_lowercase();
    let credentials = crate::db::get_user_credetials(conn, &email)
        .map_err(|error| format!("Database error: {error}"))?;

    let Some((user_id, hash)) = credentials else {
        return Ok(None);
    };

    let valid = verify_password(password, &hash)
        .map_err(|error| format!("Password verification failed: {error}"))?;

    Ok(valid.then_some(user_id))
}
