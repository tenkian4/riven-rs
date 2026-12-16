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

export interface NotificationTargetInput {
	type: "movie" | "show" | "season" | "episode";
	tmdbId?: string;
	tvdbId?: string;
	seasonNumber?: number;
	episodeNumber?: number;
}

export interface NotificationDetailsTarget {
	id: string;
	mediaType: "movie" | "tv";
	query: string;
}

export function buildNotificationDetailsTarget(
	notification: NotificationTargetInput,
): NotificationDetailsTarget | null {
	const mediaType = notification.type === "movie" ? "movie" : "tv";
	const id = notification.tmdbId ?? notification.tvdbId;
	if (!id) return null;

	const params = new URLSearchParams();
	if (!notification.tmdbId && notification.tvdbId) {
		params.set("indexer", "tvdb");
	}
	if (mediaType === "tv" && notification.seasonNumber != null) {
		params.set("season", String(notification.seasonNumber));
		if (notification.episodeNumber != null) {
			params.set("episode", String(notification.episodeNumber));
		}
	}
	return {
		id,
		mediaType,
		query: params.toString(),
	};
}
