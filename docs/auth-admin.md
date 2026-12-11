# Admin User Management API

All `/auth/admin/*` endpoints require an authenticated session whose user has the `admin` role (`401 Unauthorized` when unauthenticated, `403 Forbidden` for non-admin roles).

## Endpoints

| Method & Path | Purpose | Request Body / Query |
| :--- | :--- | :--- |
| `GET /auth/admin/list-users` | List users with active session counts, linked auth provider IDs, and passkey counts | Query: `limit` (default `100`), `sort_by` (`name`, `email`, `username`, `role`, `created_at`), `sort_direction` (`asc`, `desc`) |
| `POST /auth/admin/create-user` | Create a new local user with password | `{ "username", "email", "password", "role"?: "admin" \| "manager" \| "user" }` |
| `POST /auth/admin/update-user` | Update a user's username and/or email | `{ "user_id", "username"?, "email"? }` |
| `POST /auth/admin/update-user-role` | Change another user's role | `{ "user_id", "role": "admin" \| "manager" \| "user" }` |
| `POST /auth/admin/set-user-password` | Reset another user's password and sign out all of their sessions | `{ "user_id", "new_password" }` |
| `POST /auth/admin/revoke-user-sessions` | Sign a user out of all active sessions | `{ "user_id" }` |
| `POST /auth/admin/remove-user` | Delete another user and all associated sessions, accounts, and passkeys | `{ "user_id" }` |

## Security Invariants

- **No secret leakage:** `list-users` selects only `(user_id, provider_id)` from `auth_accounts` and never loads or returns password hashes or OAuth/OIDC tokens.
- **Last-admin protection:** `update-user-role` (with row locking inside a transaction) and `remove-user` refuse to demote or delete the last remaining `admin`.
- **Self-action safeguards:** Admins cannot change their own role, remove themselves via `remove-user`, or reset their own password via `set-user-password` (use the Profile page instead). Calling `revoke-user-sessions` on oneself preserves the caller's current session so the admin is not locked out.
- **Session invalidation on password reset:** `set-user-password` updates (or inserts) the credential hash and revokes all of the target user's active sessions in a single transaction.

## Password Sign-In Lockdown (`password_login_mode`)

Riven automatically hardens username/password sign-in once an admin has a passwordless or external sign-in method configured:

- **Modes** (`Settings → General → Network & Security → Password sign-in` or `RIVEN_SETTING__PASSWORD_LOGIN_MODE`):
  - `auto` *(default)*: Password login is enabled during initial setup, and **automatically disables for all users** as soon as at least one `admin` account has a registered passkey (`passkeys` table) or linked external auth account (`auth_accounts` row with `provider_id != 'credential'`, such as OIDC/Pocket-ID or Plex).
  - `enabled`: Forces username/password sign-in on (used for break-glass recovery or deployments that want local passwords alongside SSO).
  - `disabled`: Keeps username/password sign-in off whenever at least one admin has a passkey or external auth linked (falls back to enabled if none exist so fresh installs cannot deadlock).
- **Enforcement**:
  - When disabled, `POST /auth/sign-in/email` and `POST /auth/sign-in/username` return `403 Forbidden` before running Argon2.
  - `GET /auth/first-user` returns `{ "available": <bool>, "password_login_enabled": <bool> }`. When `password_login_enabled` is `false`, `/auth/login` hides the username/password form and displays Passkey / OIDC / Plex sign-in directly.
  - **Self-lockout guards**: `POST /auth/passkey/delete-passkey` and `POST /auth/unlink-account` refuse to remove a user's last usable sign-in method, and refuse to remove the last passkey/external method on an admin while `password_login_mode` is `disabled`.

## Break-Glass Admin Recovery (`riven auth`)

If an external IdP is unreachable or all admin passkeys are lost, recover access directly inside the container without restarting `rivenrs` (changes take effect immediately):

```sh
# Inspect effective password_login_mode and every admin's linked methods
docker exec rivenrs riven auth list-admins

# Re-enable username/password login in DB settings immediately
docker exec rivenrs riven auth enable-password-login

# Reset an admin's password, revoke their active sessions, and re-enable password login
docker exec -it rivenrs riven auth reset-admin
# Non-interactive one-time generated password (or pass --username <name> if multiple admins exist):
docker exec rivenrs riven auth reset-admin --generate

# Return to automatic password-login lockdown after re-linking passkey/OIDC
docker exec rivenrs riven auth disable-password-login
```

### Environment Variable Override

Because container environment variables strictly take precedence over DB/UI settings, setting `RIVEN_SETTING__PASSWORD_LOGIN_MODE=enabled` in your container environment (e.g. `docker-compose.yaml`) always forces password sign-in back on regardless of the DB value. Remove or unset the variable once recovery is complete so `auto` mode resumes.
