import type { PageLoad } from "./$types";
import {
	authClient,
	type AuthSession,
	type LinkedAccount,
	type OidcProviderSummary,
} from "#lib/auth-client.js";
import { createScopedLogger } from "#lib/logger.js";

const logger = createScopedLogger("profile-page");

/**
 * Profile is strictly about the signed-in user's own account. System-wide user
 * management lives under the admin-only Settings → Users tab.
 */
export const load: PageLoad = async ({ parent }) => {
	const { user } = await parent();

	const [accountsRes, oidcRes, sessionsRes] = await Promise.all([
		authClient.listAccounts(),
		authClient.oidcProviders(),
		authClient.listSessions(),
	]);

	if (accountsRes.error) {
		logger.error("failed to list linked accounts", accountsRes.error.message);
	}
	if (oidcRes.error) {
		logger.error("failed to list OIDC providers", oidcRes.error.message);
	}
	if (sessionsRes.error) {
		logger.error("failed to list sessions", sessionsRes.error.message);
	}

	return {
		user,
		accounts: accountsRes.data ?? ([] as LinkedAccount[]),
		oidcProviders: oidcRes.data ?? ([] as OidcProviderSummary[]),
		sessions: sessionsRes.data ?? ([] as AuthSession[]),
	};
};
