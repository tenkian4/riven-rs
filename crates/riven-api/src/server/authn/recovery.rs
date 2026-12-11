//! Break-glass container CLI recovery helpers (`riven auth ...`).
//!
//! Connects directly to Postgres without booting the HTTP server, queue, or
//! FUSE mount so operators can always recover admin access via `docker exec`.

use anyhow::{Result, bail};
use chrono::Utc;
use riven_core::entities::auth::{account, passkey, session, user};
use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, PaginatorTrait, QueryFilter, Set};

use super::password::{
    CREDENTIAL_PROVIDER, credential_account, effective_password_login_mode,
    is_password_login_enabled,
};
use super::random_token;
use crate::server::legacy_password::DualFormatHasher;

const MIN_PASSWORD_LENGTH: usize = 8;

/// Update `general.password_login_mode` in the database while preserving all
/// other stored general settings.
pub async fn set_password_login_mode(mode: &str) -> Result<()> {
    let normalized = mode.trim().to_ascii_lowercase();
    if !matches!(normalized.as_str(), "auto" | "enabled" | "disabled") {
        bail!("invalid mode '{mode}' — expected one of: auto, enabled, disabled");
    }

    let mut general = riven_db::repo::get_setting("general")
        .await?
        .unwrap_or_else(|| serde_json::json!({}));
    if !general.is_object() {
        general = serde_json::json!({});
    }
    if let Some(obj) = general.as_object_mut() {
        obj.insert(
            "password_login_mode".to_string(),
            serde_json::Value::String(normalized.clone()),
        );
    }
    riven_db::repo::set_setting("general", general).await?;

    println!("Updated DB general.password_login_mode = \"{normalized}\".");
    if let Ok(env_val) = std::env::var("RIVEN_SETTING__PASSWORD_LOGIN_MODE")
        && !env_val.trim().is_empty()
    {
        println!(
            "WARNING: RIVEN_SETTING__PASSWORD_LOGIN_MODE=\"{env_val}\" is set in the container \
             environment and takes precedence over the DB setting. Unset or update it to change \
             the active mode."
        );
    }
    Ok(())
}

/// Print effective password-login state and every admin user's linked auth methods.
pub async fn list_admins() -> Result<()> {
    let db = riven_db::orm();
    let mode = effective_password_login_mode().await;
    let enabled = is_password_login_enabled(db).await?;
    let env_override = std::env::var("RIVEN_SETTING__PASSWORD_LOGIN_MODE")
        .ok()
        .filter(|v| !v.trim().is_empty());

    println!(
        "password_login_mode: {mode}{}",
        env_override
            .as_deref()
            .map(|v| format!(" (overridden by RIVEN_SETTING__PASSWORD_LOGIN_MODE={v})"))
            .unwrap_or_default()
    );
    println!(
        "password_login_active: {}",
        if enabled { "enabled" } else { "disabled" }
    );

    let admins = user::Entity::find()
        .filter(user::Column::Role.eq("admin"))
        .all(db)
        .await?;
    if admins.is_empty() {
        println!("No admin users found.");
        return Ok(());
    }

    println!("\nAdmin users ({}):", admins.len());
    for admin in admins {
        let accounts = account::Entity::find()
            .filter(account::Column::UserId.eq(&admin.id))
            .all(db)
            .await?;
        let has_pw = accounts
            .iter()
            .any(|a| a.provider_id == CREDENTIAL_PROVIDER && a.password.is_some());
        let external: Vec<&str> = accounts
            .iter()
            .filter(|a| a.provider_id != CREDENTIAL_PROVIDER)
            .map(|a| a.provider_id.as_str())
            .collect();
        let passkeys = passkey::Entity::find()
            .filter(passkey::Column::UserId.eq(&admin.id))
            .count(db)
            .await?;
        let handle = admin
            .username
            .as_deref()
            .or(admin.display_username.as_deref())
            .unwrap_or("<no-username>");
        println!(
            "  - {handle} ({}) | password={} | passkeys={passkeys} | external=[{}]",
            admin.email.as_deref().unwrap_or("<no-email>"),
            if has_pw { "yes" } else { "no" },
            external.join(", ")
        );
    }
    Ok(())
}

/// Reset an admin user's password (setting a new Argon2 hash, revoking active
/// sessions, ensuring `role = "admin"`, and re-enabling password login in DB).
pub async fn reset_admin(
    username: Option<&str>,
    password: Option<String>,
    generate: bool,
) -> Result<()> {
    let db = riven_db::orm();

    let target = match username {
        Some(name) => {
            let needle = name.trim().to_ascii_lowercase();
            user::Entity::find()
                .filter(user::Column::Username.eq(&needle))
                .one(db)
                .await?
                .ok_or_else(|| anyhow::anyhow!("no user found with username '{name}'"))?
        }
        None => {
            let admins = user::Entity::find()
                .filter(user::Column::Role.eq("admin"))
                .all(db)
                .await?;
            match admins.len() {
                0 => bail!("no admin user exists in the database"),
                1 => admins.into_iter().next().expect("checked len == 1"),
                _ => {
                    let names: Vec<String> = admins
                        .iter()
                        .map(|u| {
                            u.username
                                .clone()
                                .or_else(|| u.email.clone())
                                .unwrap_or_else(|| u.id.clone())
                        })
                        .collect();
                    bail!(
                        "multiple admin users exist ({}); pass --username <name>",
                        names.join(", ")
                    );
                }
            }
        }
    };

    let (new_password, generated) = if generate {
        let token = random_token();
        let pw: String = token.chars().take(24).collect();
        (pw, true)
    } else if let Some(pw) = password {
        (pw, false)
    } else {
        use std::io::Write;
        let handle = target
            .username
            .as_deref()
            .or(target.email.as_deref())
            .unwrap_or(&target.id);
        print!("Enter new password for {handle} (min {MIN_PASSWORD_LENGTH} chars): ");
        std::io::stdout().flush()?;
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        (line.trim_end_matches(&['\r', '\n'][..]).to_string(), false)
    };

    if new_password.len() < MIN_PASSWORD_LENGTH {
        bail!("password must be at least {MIN_PASSWORD_LENGTH} characters");
    }

    let hasher = DualFormatHasher::new(db.clone());
    let hash = hasher.hash(&new_password).await?;
    let now = Utc::now();

    // Ensure the account has admin role.
    if target.role.as_deref() != Some("admin") {
        user::ActiveModel {
            id: Set(target.id.clone()),
            role: Set(Some("admin".to_string())),
            updated_at: Set(now),
            ..Default::default()
        }
        .update(db)
        .await?;
    }

    // Upsert credential account with the new Argon2 hash.
    match credential_account(db, &target.id).await? {
        Some(existing) => {
            account::ActiveModel {
                id: Set(existing.id),
                password: Set(Some(hash)),
                updated_at: Set(now),
                ..Default::default()
            }
            .update(db)
            .await?;
        }
        None => {
            account::ActiveModel {
                id: Set(uuid::Uuid::new_v4().to_string()),
                account_id: Set(target.id.clone()),
                provider_id: Set(CREDENTIAL_PROVIDER.to_string()),
                user_id: Set(target.id.clone()),
                password: Set(Some(hash)),
                created_at: Set(now),
                updated_at: Set(now),
                ..Default::default()
            }
            .insert(db)
            .await?;
        }
    }

    // Revoke all active sessions for this admin.
    let revoked = session::Entity::delete_many()
        .filter(session::Column::UserId.eq(&target.id))
        .exec(db)
        .await?
        .rows_affected;

    // Re-enable password login in DB so the admin can sign in right away.
    set_password_login_mode("enabled").await?;

    let handle = target
        .username
        .as_deref()
        .or(target.email.as_deref())
        .unwrap_or(&target.id);
    println!("Reset admin password for '{handle}' (revoked {revoked} active session(s)).");
    if generated {
        println!("Generated password (shown once): {new_password}");
    }
    println!(
        "Sign in with this password, link a passkey or OIDC provider, then switch Password \
         sign-in back to 'auto' in Settings -> General (or run `riven auth disable-password-login`)."
    );
    Ok(())
}
