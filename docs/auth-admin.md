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
