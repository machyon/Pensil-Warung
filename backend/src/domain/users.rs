//! Users and the rules for registering them.

use thiserror::Error;
use uuid::Uuid;

use super::shared::names::sanitize_display_name;
use super::shared::validation::{Validation, max_len, trim_required};

pub const MIN_PASSWORD_CHARS: usize = 8;
/// Upper bound so a huge password cannot be used to burn Argon2 CPU.
pub const MAX_PASSWORD_CHARS: usize = 128;

pub const ROLE_USER: i32 = 1;
pub const ROLE_BROADCASTER: i32 = 2;

/// A user as shown to themselves (the `user` object of the API).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: Uuid,
    pub display_name: String,
    pub username: String,
    pub email: String,
    pub role_id: i32,
    /// Role name from `roles.name` ("user" or "broadcaster").
    pub role: String,
    pub has_password: bool,
}

/// What a token is made from: who, their role and their `token_version`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Login {
    pub id: Uuid,
    pub role_id: i32,
    pub token_version: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UserInvalid {
    #[error("invalid field {}", .0.field)]
    Field(Validation),
    #[error("invalid email format")]
    EmailFormat,
    #[error("password too short")]
    PasswordTooShort { field: &'static str },
}

impl From<Validation> for UserInvalid {
    fn from(v: Validation) -> Self {
        UserInvalid::Field(v)
    }
}

/// A sign-up request before validation.
#[derive(Debug, Clone)]
pub struct RegisterInput {
    pub display_name: String,
    pub email: String,
    pub password: String,
}

/// A validated new account. `display_name` is `None` when nothing usable is left,
/// so the database picks `user <n>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewUser {
    pub email: String,
    pub display_name: Option<String>,
}

/// How the new user signs in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewIdentity {
    Password { hash: String },
    Google { sub: String },
}

/// What a verified Google ID token says about its owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoogleIdentity {
    pub sub: String,
    pub email: String,
    pub name: Option<String>,
}

impl NewUser {
    /// Validates in the order the fields are checked on the wire, and returns the
    /// password to hash next to the user.
    pub fn register(input: RegisterInput) -> Result<(NewUser, String), UserInvalid> {
        max_len("display_name", &input.display_name, 100)?;
        let email = normalize_email(&input.email)?;
        max_len("email", &email, 254)?;
        if !email.contains('@') {
            return Err(UserInvalid::EmailFormat);
        }
        check_password_len("password", &input.password)?;
        let user = NewUser {
            email,
            display_name: sanitize_display_name(&input.display_name),
        };
        Ok((user, input.password))
    }

    pub fn google(identity: &GoogleIdentity) -> NewUser {
        NewUser {
            email: normalize_google_email(&identity.email),
            display_name: identity.name.as_deref().and_then(sanitize_display_name),
        }
    }
}

pub fn normalize_google_email(raw: &str) -> String {
    raw.trim().to_lowercase()
}

pub fn normalize_email(raw: &str) -> Result<String, Validation> {
    Ok(trim_required("email", raw)?.to_lowercase())
}

pub fn check_password_len(field: &'static str, password: &str) -> Result<(), UserInvalid> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return Err(UserInvalid::PasswordTooShort { field });
    }
    Ok(max_len(field, password, MAX_PASSWORD_CHARS)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::shared::validation::ValidationKind;

    fn input(name: &str, email: &str, password: &str) -> RegisterInput {
        RegisterInput {
            display_name: name.into(),
            email: email.into(),
            password: password.into(),
        }
    }

    #[test]
    fn register_normalizes_and_sanitizes() {
        let (user, pw) =
            NewUser::register(input("Déwi *Sari*", "  Dewi@Example.COM ", "rahasia123")).unwrap();
        assert_eq!(user.email, "dewi@example.com");
        assert_eq!(user.display_name.as_deref(), Some("Dewi Sari"));
        assert_eq!(pw, "rahasia123");
        let (user, _) = NewUser::register(input("!!!", "a@b.c", "rahasia123")).unwrap();
        assert_eq!(user.display_name, None);
    }

    #[test]
    fn register_reports_the_first_error() {
        let long = "x".repeat(101);
        assert_eq!(
            NewUser::register(input(&long, "", "")).unwrap_err(),
            UserInvalid::Field(Validation {
                field: "display_name",
                kind: ValidationKind::TooLong { max: 100 }
            })
        );
        assert_eq!(
            NewUser::register(input("a", "  ", "")).unwrap_err(),
            UserInvalid::Field(Validation {
                field: "email",
                kind: ValidationKind::Blank
            })
        );
        assert_eq!(
            NewUser::register(input("a", "nope", "")).unwrap_err(),
            UserInvalid::EmailFormat
        );
        assert_eq!(
            NewUser::register(input("a", "a@b.c", "short")).unwrap_err(),
            UserInvalid::PasswordTooShort { field: "password" }
        );
        assert!(matches!(
            check_password_len("password", &"x".repeat(129)),
            Err(UserInvalid::Field(_))
        ));
    }
}
