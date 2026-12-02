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
    #[error("invalid username")]
    Username,
    #[error("invalid display name")]
    DisplayName,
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
    /// Issued-at, unix seconds, when the token says so.
    pub iat: Option<i64>,
}

impl NewUser {
    /// Validates in the order the fields are checked on the wire, and returns the
    /// password to hash next to the user.
    pub fn register(input: RegisterInput) -> Result<(NewUser, String), UserInvalid> {
        max_len("display_name", &input.display_name, 100)?;
        let email = check_email(&input.email)?;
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

/// A normalized email that is short enough and has an `@`.
pub fn check_email(raw: &str) -> Result<String, UserInvalid> {
    let email = normalize_email(raw)?;
    max_len("email", &email, 254)?;
    if !email.contains('@') {
        return Err(UserInvalid::EmailFormat);
    }
    Ok(email)
}

/// 3-30 characters: lowercase letters, digits and underscores.
pub fn check_username(s: &str) -> Result<(), UserInvalid> {
    let ok = (3..=30).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if ok {
        Ok(())
    } else {
        Err(UserInvalid::Username)
    }
}

/// The sanitized display name to store: 1-50 characters after cleaning.
pub fn clean_display_name(raw: &str) -> Result<String, UserInvalid> {
    max_len("display_name", raw, 100)?;
    sanitize_display_name(raw)
        .filter(|n| n.chars().count() <= 50)
        .ok_or(UserInvalid::DisplayName)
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
    fn username_and_display_name_rules() {
        assert!(check_username("warung_ani1").is_ok());
        for bad in ["ab", "Ani", "a b c", &"x".repeat(31)] {
            assert_eq!(check_username(bad), Err(UserInvalid::Username));
        }
        assert_eq!(clean_display_name(" Déwi  *Sari* ").unwrap(), "Dewi Sari");
        assert_eq!(clean_display_name("!!!"), Err(UserInvalid::DisplayName));
        assert_eq!(
            clean_display_name(&"x".repeat(51)),
            Err(UserInvalid::DisplayName)
        );
        assert!(matches!(
            clean_display_name(&"x".repeat(101)),
            Err(UserInvalid::Field(_))
        ));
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
