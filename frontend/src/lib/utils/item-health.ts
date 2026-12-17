import type { ItemHealthKind, ItemHealthStatus } from "#lib/gql/schema.js";

/**
 * Whether an item is in a state (or has stored files) where running a live
 * Usenet/Debrid file health check makes sense.
 */
export function itemMayHaveFiles(
	state: string | null | undefined,
	fileCount?: number | null,
): boolean {
	if ((fileCount ?? 0) > 0) return true;
	const normalized = state?.toLowerCase();
	return (
		normalized === "completed" ||
		normalized === "partiallycompleted" ||
		normalized === "partially_completed" ||
		normalized === "ongoing" ||
		normalized === "paused"
	);
}

export interface HealthBadgePresentation {
	label: string;
	variant: "default" | "secondary" | "destructive" | "outline";
}

export function healthStatusBadge(status: ItemHealthStatus): HealthBadgePresentation {
	switch (status) {
		case "HEALTHY":
			return { label: "Healthy", variant: "default" };
		case "REFRESHED":
			return { label: "Link refreshed", variant: "secondary" };
		case "UNHEALTHY":
			return { label: "Broken", variant: "destructive" };
		case "UNKNOWN":
			return { label: "Unverified", variant: "outline" };
	}
}

export function healthKindLabel(kind: ItemHealthKind): string {
	switch (kind) {
		case "USENET":
			return "Usenet";
		case "DEBRID":
			return "Debrid";
		case "LOCAL":
			return "Local (Pinned)";
		case "UNKNOWN":
			return "Unknown";
	}
}
