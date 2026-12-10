export type NotificationFilterTab =
	| "all"
	| "unread"
	| "movies"
	| "shows"
	| "alerts";

export interface FilterableNotification {
	title: string;
	message: string;
	type: "movie" | "show" | "season" | "episode";
	severity: "success" | "warning" | "error";
	read: boolean;
}

export function filterNotifications<T extends FilterableNotification>(
	notifications: readonly T[],
	activeFilter: NotificationFilterTab,
	searchQuery: string,
): T[] {
	const q = searchQuery.trim().toLowerCase();
	return notifications.filter((n) => {
		if (activeFilter === "unread" && n.read) return false;
		if (activeFilter === "movies" && n.type !== "movie") return false;
		if (
			activeFilter === "shows" &&
			n.type !== "show" &&
			n.type !== "season" &&
			n.type !== "episode"
		) {
			return false;
		}
		if (activeFilter === "alerts" && n.severity === "success") return false;
		if (
			q &&
			!n.title.toLowerCase().includes(q) &&
			!n.message.toLowerCase().includes(q) &&
			!n.type.toLowerCase().includes(q)
		) {
			return false;
		}
		return true;
	});
}
