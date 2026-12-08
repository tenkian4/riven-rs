import type { PageLoad } from "./$types";
import { requireCapability } from "#lib/permissions.js";

export const load = (async ({ parent }) => {
	const { permissions } = await parent();
	requireCapability(permissions, "RETRY_ITEMS");
	return {};
}) satisfies PageLoad;
