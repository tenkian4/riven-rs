import type { PageLoad } from "./$types";
import { authClient, type LinkedAccount } from "#lib/auth-client.js";
import { createScopedLogger } from "#lib/logger.js";

const logger = createScopedLogger("profile-page");

/**
 * Profile is strictly about the signed-in user's own account. System-wide user
 * management lives under the admin-only Settings → Users tab.
 */
export const load: PageLoad = async ({ parent }) => {
	const { user } = await parent();

	const { data, error } = await authClient.listAccounts();
	if (error) logger.error("failed to list linked accounts", error.message);

	return {
		user,
		accounts: data ?? ([] as LinkedAccount[]),
	};
};
