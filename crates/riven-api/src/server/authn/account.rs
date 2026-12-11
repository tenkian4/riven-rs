//! Account management: the signed-in user's own account, plus the admin's
//! user management. Users and sessions serialize as their entities; account
//! rows are mapped by hand because they carry the password hash and provider
//! tokens.

use std::collections::{BTreeSet, HashMap};

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, header::SET_COOKIE};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use riven_core::auth::UserRole;
use riven_core::entities::auth::{account, passkey, session, user, verification};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, EntityTrait, PaginatorTrait, QueryFilter,
    QueryOrder, QuerySelect, Set, TransactionTrait,
};
use serde::Deserialize;
use serde_json::json;

use super::password::{
    CREDENTIAL_PROVIDER, create_user_with_password, credential_account, insert_credential_account,
    normalize_email, normalize_username, validate_password,
};
use super::session::{
    SessionState, authenticate, clear_session_cookie, require_user, revoke_session,
};
use super::{ApiError, ApiResult};
use crate::server::ApiState;
use crate::server::auth::role_from_user;

pub(super) async fn get_session(
    State(state): State<ApiState>,
    headers: HeaderMap,
) -> ApiResult<Json<serde_json::Value>> {
    match authenticate(&state.auth, &headers).await? {
        SessionState::Valid { user, session } => {
            Ok(Json(json!({ "user": user, "session": session })))
        }
        _ => Err(ApiError::unauthorized("Not signed in")),
    }
}

pub(super) async fn sign_out(
    State(state): State<ApiState>,
    headers: HeaderMap,
) -> ApiResult<Response> {
    let auth = &state.auth;
    revoke_session(auth, &headers).await?;
    Ok((
        [(SET_COOKIE, clear_session_cookie(auth.cookie_secure))],
        Json(json!({ "success": true })),
    )
        .into_response())
}

#[derive(Deserialize)]
pub(super) struct UpdateUser {
    username: Option<String>,
    image: Option<String>,
}

/// Partial update: omitted fields are left alone. Email is deliberately not
/// accepted here — `/change-email` owns it.
pub(super) async fn update_user(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<UpdateUser>,
) -> ApiResult<Json<serde_json::Value>> {
    let auth = &state.auth;
    let (user, _) = require_user(auth, &headers).await?;
    if body.username.is_none() && body.image.is_none() {
        return Err(ApiError::bad_request("No fields to update"));
    }

    let mut update = user::ActiveModel {
        id: Set(user.id.clone()),
        updated_at: Set(Utc::now()),
        ..Default::default()
    };

    if let Some(raw) = &body.username {
        let username = normalize_username(raw)?;
        let taken = user::Entity::find()
            .filter(user::Column::Username.eq(&username))
            .filter(user::Column::Id.ne(&user.id))
            .one(&auth.db)
            .await?
            .is_some();
        if taken {
            return Err(ApiError::bad_request("Username is already taken"));
        }
        // `name` mirrors `username` (migration m037): one identity, two columns.
        update.username = Set(Some(username.clone()));
        update.name = Set(Some(username));
        update.display_username = Set(Some(raw.trim().to_string()));
    }
    if let Some(image) = body.image {
        let image = image.trim().to_string();
        update.image = Set((!image.is_empty()).then_some(image));
    }

    update.update(&auth.db).await?;
    Ok(Json(json!({ "status": true })))
}

/// Confirms whoever is holding the session also knows the password.
///
/// `Ok(false)` means there is nothing to confirm against: the account signs in
/// through OAuth or a passkey and has no credential row, so the session itself
/// is the only proof available. Callers decide whether that is good enough.
async fn confirm_password(
    auth: &super::AuthService,
    user_id: &str,
    password: Option<&str>,
) -> ApiResult<bool> {
    let Some(hash) = credential_account(&auth.db, user_id)
        .await?
        .and_then(|account| account.password)
    else {
        return Ok(false);
    };
    let password =
        password.ok_or_else(|| ApiError::bad_request("Your current password is required"))?;
    let verified = auth
        .hasher
        .verify(&hash, password)
        .await
        .map_err(|error| ApiError::internal("Password verification failed", error))?;
    if !verified {
        return Err(ApiError::bad_request("Invalid password"));
    }
    Ok(true)
}

#[derive(Deserialize)]
pub(super) struct ChangeEmail {
    new_email: String,
    /// Absent only for accounts that have no password at all.
    current_password: Option<String>,
}

/// Direct update, no confirmation mail — riven has no mail provider, and a
/// gate that can never be passed is worse than no gate. The password is the
/// gate instead: the address is the handle a password reset is sent to, so
/// letting a borrowed session move it hands over the account.
pub(super) async fn change_email(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<ChangeEmail>,
) -> ApiResult<Json<serde_json::Value>> {
    let auth = &state.auth;
    let (user, _) = require_user(auth, &headers).await?;
    confirm_password(auth, &user.id, body.current_password.as_deref()).await?;
    let email = normalize_email(&body.new_email)?;

    let taken = user::Entity::find()
        .filter(user::Column::Email.eq(&email))
        .filter(user::Column::Id.ne(&user.id))
        .one(&auth.db)
        .await?
        .is_some();
    if taken {
        return Err(ApiError::bad_request("Email is already in use"));
    }

    user::ActiveModel {
        id: Set(user.id),
        email: Set(Some(email)),
        email_verified: Set(false),
        updated_at: Set(Utc::now()),
        ..Default::default()
    }
    .update(&auth.db)
    .await?;
    Ok(Json(json!({ "status": true })))
}

#[derive(Deserialize)]
pub(super) struct DeleteUser {
    password: String,
}

/// Deletes the caller's own account. The password is the confirmation step:
/// without it, a borrowed session could destroy the account.
pub(super) async fn delete_user(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<DeleteUser>,
) -> ApiResult<Response> {
    let auth = &state.auth;
    let (user, _) = require_user(auth, &headers).await?;

    if !confirm_password(auth, &user.id, Some(&body.password)).await? {
        return Err(ApiError::bad_request(
            "No password is set on this account; ask an admin to remove it",
        ));
    }

    let tx = auth.db.begin().await?;
    delete_user_rows(&tx, &user.id).await?;
    tx.commit().await?;
    tracing::info!(user_id = %user.id, "account self-deleted");
    Ok((
        [(SET_COOKIE, clear_session_cookie(auth.cookie_secure))],
        Json(json!({ "success": true })),
    )
        .into_response())
}

/// Everything hanging off a user, children first. Runs inside the caller's
/// transaction: a failure partway through would otherwise strand a user with
/// no credential, or credentials with no user.
async fn delete_user_rows(db: &impl ConnectionTrait, user_id: &str) -> Result<(), sea_orm::DbErr> {
    session::Entity::delete_many()
        .filter(session::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    account::Entity::delete_many()
        .filter(account::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    passkey::Entity::delete_many()
        .filter(passkey::Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    // Pending password resets point at the user via `value`.
    verification::Entity::delete_many()
        .filter(verification::Column::Value.eq(user_id))
        .exec(db)
        .await?;
    user::Entity::delete_by_id(user_id).exec(db).await?;
    Ok(())
}

pub(super) async fn list_accounts(
    State(state): State<ApiState>,
    headers: HeaderMap,
) -> ApiResult<Json<serde_json::Value>> {
    let auth = &state.auth;
    let (user, _) = require_user(auth, &headers).await?;
    let accounts = account::Entity::find()
        .filter(account::Column::UserId.eq(&user.id))
        .all(&auth.db)
        .await?;
    Ok(Json(
        accounts
            .iter()
            .map(|a| {
                json!({
                    "id": a.id,
                    "provider_id": a.provider_id,
                    "account_id": a.account_id,
                    "created_at": a.created_at,
                })
            })
            .collect(),
    ))
}

#[derive(Deserialize)]
pub(super) struct UnlinkAccount {
    provider_id: String,
}

pub(super) async fn unlink_account(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<UnlinkAccount>,
) -> ApiResult<Json<serde_json::Value>> {
    let auth = &state.auth;
    let (user, _) = require_user(auth, &headers).await?;

    // The credential row is where the password hash lives, and the password is
    // what `/change-email` and `/delete-user` confirm against. Deleting it here
    // would disarm both gates without ever proving the password — a borrowed
    // session could unlink, then move the email it holds. Passwords are managed
    // through `/change-password`, which does prove it.
    if body.provider_id == CREDENTIAL_PROVIDER {
        return Err(ApiError::bad_request(
            "The password sign-in can't be unlinked; change your password instead",
        ));
    }

    let accounts = account::Entity::find()
        .filter(account::Column::UserId.eq(&user.id))
        .all(&auth.db)
        .await?;
    let matching: Vec<&account::Model> = accounts
        .iter()
        .filter(|a| a.provider_id == body.provider_id)
        .collect();
    if matching.is_empty() {
        return Err(ApiError::bad_request("No such linked account"));
    }
    // Removing the last sign-in method would strand the user permanently.
    if matching.len() == accounts.len() {
        return Err(ApiError::bad_request("You can't unlink your last account"));
    }
    super::password::ensure_can_remove_passwordless_method(
        &auth.db,
        &user,
        None,
        Some(&body.provider_id),
    )
    .await?;

    let ids: Vec<String> = matching.iter().map(|a| a.id.clone()).collect();
    account::Entity::delete_many()
        .filter(account::Column::Id.is_in(ids))
        .exec(&auth.db)
        .await?;
    Ok(Json(json!({ "status": true })))
}

pub(super) async fn list_sessions(
    State(state): State<ApiState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<session::Model>>> {
    let auth = &state.auth;
    let (user, _) = require_user(auth, &headers).await?;
    let sessions = session::Entity::find()
        .filter(session::Column::UserId.eq(&user.id))
        .filter(session::Column::ExpiresAt.gt(Utc::now()))
        .all(&auth.db)
        .await?;
    Ok(Json(sessions))
}

// --- Per-user Appearance (custom themes + active theme) ---------------------

const MAX_CUSTOM_THEMES_PER_USER: usize = 20;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub(super) struct UserAppearance {
    #[serde(default)]
    pub active_theme: Option<String>,
    #[serde(default)]
    pub custom_themes: Vec<CustomThemeEntry>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct CustomThemeEntry {
    pub key: String,
    pub name: String,
    pub bg: String,
    pub card: String,
    pub fg: String,
    pub primary: String,
    pub accent: String,
    pub border: String,
    pub radius: String,
    #[serde(default = "default_theme_font")]
    pub font: String,
}

fn default_theme_font() -> String {
    "oxanium".to_string()
}

fn is_valid_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn is_valid_slug(s: &str, max_len: usize) -> bool {
    !s.is_empty()
        && s.len() <= max_len
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn validate_appearance(mut body: UserAppearance) -> ApiResult<UserAppearance> {
    if body.custom_themes.len() > MAX_CUSTOM_THEMES_PER_USER {
        return Err(ApiError::bad_request(format!(
            "At most {MAX_CUSTOM_THEMES_PER_USER} custom themes are allowed per user"
        )));
    }

    if let Some(ref active) = body.active_theme {
        let trimmed = active.trim();
        if trimmed.is_empty() {
            body.active_theme = None;
        } else if !is_valid_slug(trimmed, 64) {
            return Err(ApiError::bad_request("Invalid active theme identifier"));
        } else {
            body.active_theme = Some(trimmed.to_string());
        }
    }

    for t in &mut body.custom_themes {
        if !t.key.starts_with("custom-") || !is_valid_slug(&t.key, 56) {
            return Err(ApiError::bad_request("Invalid custom theme key"));
        }
        let name = t.name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return Err(ApiError::bad_request(
                "Custom theme name must be 1–40 characters",
            ));
        }
        t.name = name.to_string();

        for color in [
            &mut t.bg,
            &mut t.card,
            &mut t.fg,
            &mut t.primary,
            &mut t.accent,
            &mut t.border,
        ] {
            let trimmed = color.trim().to_ascii_lowercase();
            if !is_valid_hex(&trimmed) {
                return Err(ApiError::bad_request(
                    "Theme colors must be 6-digit hex values (#rrggbb)",
                ));
            }
            *color = trimmed;
        }

        if !matches!(t.radius.as_str(), "0.25rem" | "0.5rem" | "0.75rem") {
            return Err(ApiError::bad_request("Invalid theme corner radius"));
        }
        if !matches!(t.font.as_str(), "oxanium" | "sans" | "mono" | "serif") {
            return Err(ApiError::bad_request("Invalid theme font family"));
        }
    }

    Ok(body)
}

fn appearance_setting_key(user_id: &str) -> String {
    format!("user.{user_id}.appearance")
}

pub(super) async fn get_appearance(
    State(state): State<ApiState>,
    headers: HeaderMap,
) -> ApiResult<Json<UserAppearance>> {
    let auth = &state.auth;
    let (user, _) = require_user(auth, &headers).await?;
    let key = appearance_setting_key(&user.id);
    let stored = riven_db::repo::get_setting(&key)
        .await
        .map_err(|e| ApiError::internal("Failed to load appearance settings", e))?;
    let appearance = stored
        .and_then(|v| serde_json::from_value::<UserAppearance>(v).ok())
        .unwrap_or_default();
    Ok(Json(appearance))
}

pub(super) async fn save_appearance(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<UserAppearance>,
) -> ApiResult<Json<UserAppearance>> {
    let auth = &state.auth;
    let (user, _) = require_user(auth, &headers).await?;
    let validated = validate_appearance(body)?;
    let key = appearance_setting_key(&user.id);
    let value = serde_json::to_value(&validated)
        .map_err(|e| ApiError::internal("Failed to serialize appearance settings", e))?;
    riven_db::repo::set_setting(&key, value)
        .await
        .map_err(|e| ApiError::internal("Failed to save appearance settings", e))?;
    Ok(Json(validated))
}

// --- Admin ------------------------------------------------------------------

async fn require_admin_with_session(
    state: &ApiState,
    headers: &HeaderMap,
) -> ApiResult<(user::Model, session::Model)> {
    let (user, sess) = require_user(&state.auth, headers).await?;
    if role_from_user(user.role.as_deref()) != UserRole::Admin {
        return Err(ApiError::forbidden("Admin role required"));
    }
    Ok((user, sess))
}

async fn require_admin(state: &ApiState, headers: &HeaderMap) -> ApiResult<user::Model> {
    Ok(require_admin_with_session(state, headers).await?.0)
}

fn enrich_user_json(
    u: user::Model,
    active_sessions: i64,
    providers: Vec<String>,
    passkey_count: i64,
) -> serde_json::Value {
    json!({
        "id": u.id,
        "name": u.name,
        "email": u.email,
        "email_verified": u.email_verified,
        "image": u.image,
        "username": u.username,
        "display_username": u.display_username,
        "role": u.role,
        "created_at": u.created_at,
        "updated_at": u.updated_at,
        "active_sessions": active_sessions,
        "providers": providers,
        "passkey_count": passkey_count,
    })
}

fn validate_role_name(raw: &str) -> ApiResult<&'static str> {
    match raw {
        "admin" => Ok("admin"),
        "manager" => Ok("manager"),
        "user" => Ok("user"),
        other => Err(ApiError::bad_request(format!("Unknown role: {other}"))),
    }
}

fn ensure_admin_update_has_fields(body: &AdminUpdateUser) -> ApiResult<()> {
    if body.username.is_none() && body.email.is_none() {
        return Err(ApiError::bad_request("No fields to update"));
    }
    Ok(())
}

fn ensure_not_self_password_reset(caller_id: &str, target_id: &str) -> ApiResult<()> {
    if target_id == caller_id {
        return Err(ApiError::bad_request(
            "Use your Profile page to change your own password",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct ListUsersQuery {
    limit: Option<u64>,
    sort_by: Option<String>,
    sort_direction: Option<String>,
}

pub(super) async fn list_users(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Query(query): Query<ListUsersQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let _ = require_admin(&state, &headers).await?;
    let db = &state.auth.db;

    let column = match query.sort_by.as_deref() {
        Some("name") => user::Column::Name,
        Some("email") => user::Column::Email,
        Some("username") => user::Column::Username,
        Some("role") => user::Column::Role,
        _ => user::Column::CreatedAt,
    };
    let order = if query.sort_direction.as_deref() == Some("desc") {
        sea_orm::Order::Desc
    } else {
        sea_orm::Order::Asc
    };

    let total = user::Entity::find().count(db).await?;
    let users = user::Entity::find()
        .order_by(column, order)
        .limit(query.limit.unwrap_or(100))
        .all(db)
        .await?;

    let user_ids: Vec<String> = users.iter().map(|u| u.id.clone()).collect();
    let mut session_counts: HashMap<String, i64> = HashMap::new();
    let mut providers_by_user: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut passkey_counts: HashMap<String, i64> = HashMap::new();

    if !user_ids.is_empty() {
        let active_session_users: Vec<String> = session::Entity::find()
            .filter(session::Column::UserId.is_in(user_ids.clone()))
            .filter(session::Column::ExpiresAt.gt(Utc::now()))
            .select_only()
            .column(session::Column::UserId)
            .into_tuple()
            .all(db)
            .await?;
        for uid in active_session_users {
            *session_counts.entry(uid).or_insert(0) += 1;
        }

        // Select only (user_id, provider_id) — never load password hashes or OAuth tokens.
        let account_rows: Vec<(String, String)> = account::Entity::find()
            .filter(account::Column::UserId.is_in(user_ids.clone()))
            .select_only()
            .column(account::Column::UserId)
            .column(account::Column::ProviderId)
            .into_tuple()
            .all(db)
            .await?;
        for (uid, provider_id) in account_rows {
            providers_by_user
                .entry(uid)
                .or_default()
                .insert(provider_id);
        }

        let passkey_users: Vec<String> = passkey::Entity::find()
            .filter(passkey::Column::UserId.is_in(user_ids))
            .select_only()
            .column(passkey::Column::UserId)
            .into_tuple()
            .all(db)
            .await?;
        for uid in passkey_users {
            *passkey_counts.entry(uid).or_insert(0) += 1;
        }
    }

    let enriched: Vec<serde_json::Value> = users
        .into_iter()
        .map(|u| {
            let active_sessions = session_counts.get(&u.id).copied().unwrap_or(0);
            let providers: Vec<String> = providers_by_user
                .remove(&u.id)
                .map(|s| s.into_iter().collect())
                .unwrap_or_default();
            let passkey_count = passkey_counts.get(&u.id).copied().unwrap_or(0);
            enrich_user_json(u, active_sessions, providers, passkey_count)
        })
        .collect();

    Ok(Json(json!({ "users": enriched, "total": total })))
}

#[derive(Deserialize)]
pub(super) struct CreateUser {
    username: String,
    email: String,
    password: String,
    role: Option<String>,
}

pub(super) async fn create_user(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<CreateUser>,
) -> ApiResult<Json<serde_json::Value>> {
    let _ = require_admin(&state, &headers).await?;
    let role = validate_role_name(body.role.as_deref().unwrap_or("user"))?;
    let user = create_user_with_password(
        &state.auth,
        &state.auth.db,
        &body.username,
        &body.email,
        &body.password,
        role,
    )
    .await?;
    Ok(Json(json!({ "user": user })))
}

#[derive(Deserialize)]
pub(super) struct UpdateUserRole {
    user_id: String,
    role: String,
}

pub(super) async fn update_user_role(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<UpdateUserRole>,
) -> ApiResult<Json<serde_json::Value>> {
    let caller = require_admin(&state, &headers).await?;
    let db = &state.auth.db;

    let role = validate_role_name(body.role.as_str())?;

    if body.user_id == caller.id {
        return Err(ApiError::bad_request("Cannot change your own role"));
    }

    // Demoting the last admin would leave an instance nobody can administer.
    // `target` is fetched (and locked) inside the transaction, not before it:
    // reading it beforehand would let a concurrent request promote it to
    // admin in between, so this guard would evaluate against a stale
    // "not admin" role and skip the admin count entirely. Counting and
    // updating as separate statements would race too — two admins demoting
    // each other at the same time could each see "2 admins" and both
    // proceed, leaving zero. `FOR UPDATE` inside a transaction locks every
    // admin row for its duration, so a concurrent demotion blocks until this
    // one commits (or rolls back) and then re-counts against the result.
    let tx = db.begin().await?;
    let target = user::Entity::find_by_id(&body.user_id)
        .lock_exclusive()
        .one(&tx)
        .await?
        .ok_or_else(|| ApiError::bad_request("No such user"))?;
    if role_from_user(target.role.as_deref()) == UserRole::Admin && role != "admin" {
        let admin_ids: Vec<String> = user::Entity::find()
            .filter(user::Column::Role.eq("admin"))
            .select_only()
            .column(user::Column::Id)
            .lock_exclusive()
            .into_tuple()
            .all(&tx)
            .await?;
        if admin_ids.len() <= 1 {
            return Err(ApiError::bad_request("Cannot demote the last admin"));
        }
    }

    let updated = user::ActiveModel {
        id: Set(target.id),
        role: Set(Some(role.to_string())),
        updated_at: Set(Utc::now()),
        ..Default::default()
    }
    .update(&tx)
    .await?;
    tx.commit().await?;
    tracing::info!(user_id = %updated.id, role, by = %caller.id, "user role changed by admin");
    Ok(Json(json!({ "user": updated })))
}

#[derive(Deserialize)]
pub(super) struct RemoveUser {
    user_id: String,
}

pub(super) async fn remove_user(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<RemoveUser>,
) -> ApiResult<Json<serde_json::Value>> {
    let caller = require_admin(&state, &headers).await?;
    let db = &state.auth.db;

    if body.user_id == caller.id {
        return Err(ApiError::bad_request(
            "Use delete-user to remove your own account",
        ));
    }
    let target = user::Entity::find_by_id(&body.user_id)
        .one(db)
        .await?
        .ok_or_else(|| ApiError::bad_request("No such user"))?;

    // Removing the last admin would leave an instance nobody can administer.
    if role_from_user(target.role.as_deref()) == UserRole::Admin {
        let admins = user::Entity::find()
            .filter(user::Column::Role.eq("admin"))
            .count(db)
            .await?;
        if admins <= 1 {
            return Err(ApiError::bad_request("Cannot remove the last admin"));
        }
    }

    let tx = db.begin().await?;
    delete_user_rows(&tx, &target.id).await?;
    tx.commit().await?;
    tracing::info!(user_id = %target.id, by = %caller.id, "user removed by admin");
    Ok(Json(json!({ "success": true })))
}

#[derive(Deserialize)]
pub(super) struct AdminUpdateUser {
    user_id: String,
    username: Option<String>,
    email: Option<String>,
}

pub(super) async fn admin_update_user(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<AdminUpdateUser>,
) -> ApiResult<Json<serde_json::Value>> {
    let caller = require_admin(&state, &headers).await?;
    ensure_admin_update_has_fields(&body)?;

    let db = &state.auth.db;
    let target = user::Entity::find_by_id(&body.user_id)
        .one(db)
        .await?
        .ok_or_else(|| ApiError::bad_request("No such user"))?;

    let mut update = user::ActiveModel {
        id: Set(target.id.clone()),
        updated_at: Set(Utc::now()),
        ..Default::default()
    };

    if let Some(raw) = &body.username {
        let username = normalize_username(raw)?;
        let taken = user::Entity::find()
            .filter(user::Column::Username.eq(&username))
            .filter(user::Column::Id.ne(&target.id))
            .one(db)
            .await?
            .is_some();
        if taken {
            return Err(ApiError::bad_request("Username is already taken"));
        }
        update.username = Set(Some(username.clone()));
        update.name = Set(Some(username));
        update.display_username = Set(Some(raw.trim().to_string()));
    }

    if let Some(raw) = &body.email {
        let email = normalize_email(raw)?;
        let taken = user::Entity::find()
            .filter(user::Column::Email.eq(&email))
            .filter(user::Column::Id.ne(&target.id))
            .one(db)
            .await?
            .is_some();
        if taken {
            return Err(ApiError::bad_request("Email is already in use"));
        }
        update.email = Set(Some(email));
        update.email_verified = Set(false);
    }

    let updated = update.update(db).await?;
    tracing::info!(user_id = %updated.id, by = %caller.id, "user details updated by admin");
    Ok(Json(json!({ "user": updated })))
}

#[derive(Deserialize)]
pub(super) struct AdminSetUserPassword {
    user_id: String,
    new_password: String,
}

/// Resets another user's password and revokes all of their active sessions so
/// any compromised or old device is signed out immediately.
pub(super) async fn admin_set_user_password(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<AdminSetUserPassword>,
) -> ApiResult<Json<serde_json::Value>> {
    let caller = require_admin(&state, &headers).await?;
    ensure_not_self_password_reset(&caller.id, &body.user_id)?;
    validate_password(&body.new_password)?;

    let auth = &state.auth;
    let target = user::Entity::find_by_id(&body.user_id)
        .one(&auth.db)
        .await?
        .ok_or_else(|| ApiError::bad_request("No such user"))?;

    let new_hash = auth
        .hasher
        .hash(&body.new_password)
        .await
        .map_err(|error| ApiError::internal("Password hashing failed", error))?;

    let tx = auth.db.begin().await?;
    if let Some(existing) = credential_account(&tx, &target.id).await? {
        account::ActiveModel {
            id: Set(existing.id),
            password: Set(Some(new_hash)),
            updated_at: Set(Utc::now()),
            ..Default::default()
        }
        .update(&tx)
        .await?;
    } else {
        insert_credential_account(&tx, &target.id, new_hash).await?;
    }

    let revoked = session::Entity::delete_many()
        .filter(session::Column::UserId.eq(&target.id))
        .exec(&tx)
        .await?
        .rows_affected;
    tx.commit().await?;

    tracing::info!(
        user_id = %target.id,
        revoked_sessions = revoked,
        by = %caller.id,
        "user password reset by admin"
    );
    Ok(Json(
        json!({ "success": true, "revoked_sessions": revoked }),
    ))
}

#[derive(Deserialize)]
pub(super) struct AdminRevokeUserSessions {
    user_id: String,
}

/// Signs a user out of all active devices. When called on the admin's own
/// account, preserves the caller's current session so they aren't locked out.
pub(super) async fn admin_revoke_user_sessions(
    State(state): State<ApiState>,
    headers: HeaderMap,
    Json(body): Json<AdminRevokeUserSessions>,
) -> ApiResult<Json<serde_json::Value>> {
    let (caller, caller_session) = require_admin_with_session(&state, &headers).await?;
    let db = &state.auth.db;

    let target = user::Entity::find_by_id(&body.user_id)
        .one(db)
        .await?
        .ok_or_else(|| ApiError::bad_request("No such user"))?;

    let mut delete = session::Entity::delete_many().filter(session::Column::UserId.eq(&target.id));
    if target.id == caller.id {
        delete = delete.filter(session::Column::Id.ne(&caller_session.id));
    }
    let revoked = delete.exec(db).await?.rows_affected;

    tracing::info!(
        user_id = %target.id,
        revoked_sessions = revoked,
        by = %caller.id,
        "user sessions revoked by admin"
    );
    Ok(Json(json!({ "success": true, "revoked": revoked })))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_user() -> user::Model {
        let now = Utc::now();
        user::Model {
            id: "user-1".to_string(),
            name: Some("kris".to_string()),
            email: Some("kris@example.com".to_string()),
            email_verified: true,
            image: None,
            username: Some("kris".to_string()),
            display_username: Some("Kris".to_string()),
            role: Some("admin".to_string()),
            created_at: now,
            updated_at: now,
        }
    }

    #[test]
    fn enrich_user_json_includes_counts_and_excludes_secrets() {
        let payload = enrich_user_json(
            sample_user(),
            2,
            vec!["credential".to_string(), "pocket-id".to_string()],
            1,
        );
        let obj = payload.as_object().expect("enriched user is a JSON object");

        assert_eq!(obj["id"], "user-1");
        assert_eq!(obj["display_username"], "Kris");
        assert_eq!(obj["role"], "admin");
        assert_eq!(obj["active_sessions"], 2);
        assert_eq!(obj["providers"], json!(["credential", "pocket-id"]));
        assert_eq!(obj["passkey_count"], 1);

        // Security invariant: never expose password hashes or OAuth tokens.
        for forbidden in [
            "password",
            "password_hash",
            "access_token",
            "refresh_token",
            "id_token",
        ] {
            assert!(
                !obj.contains_key(forbidden),
                "enriched user JSON must not contain {forbidden}"
            );
        }
    }

    #[test]
    fn validate_role_name_accepts_known_roles_and_rejects_others() {
        assert_eq!(validate_role_name("admin").ok(), Some("admin"));
        assert_eq!(validate_role_name("manager").ok(), Some("manager"));
        assert_eq!(validate_role_name("user").ok(), Some("user"));
        assert!(validate_role_name("superadmin").is_err());
        assert!(validate_role_name("").is_err());
        assert!(validate_role_name("Admin").is_err());
    }

    #[test]
    fn admin_update_user_rejects_empty_payload() {
        let empty = AdminUpdateUser {
            user_id: "user-2".to_string(),
            username: None,
            email: None,
        };
        assert!(ensure_admin_update_has_fields(&empty).is_err());

        let with_username = AdminUpdateUser {
            user_id: "user-2".to_string(),
            username: Some("alice".to_string()),
            email: None,
        };
        assert!(ensure_admin_update_has_fields(&with_username).is_ok());
    }

    #[test]
    fn admin_set_user_password_blocks_self_reset() {
        assert!(ensure_not_self_password_reset("admin-1", "admin-1").is_err());
        assert!(ensure_not_self_password_reset("admin-1", "user-2").is_ok());
    }

    #[test]
    fn admin_password_and_identity_validation_rejects_invalid_inputs() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("long-enough-pw").is_ok());

        assert_eq!(
            normalize_username("  Alice_1 ").ok().as_deref(),
            Some("alice_1")
        );
        assert!(normalize_username("  ").is_err());

        assert_eq!(
            normalize_email("  Alice@Example.COM ").ok().as_deref(),
            Some("alice@example.com")
        );
        assert!(normalize_email("not-an-email").is_err());
    }
}
