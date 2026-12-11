import { gqlSubscribeClient } from "#lib/graphql-client.js";
import { createScopedLogger } from "#lib/logger.js";
import { SvelteSet } from "svelte/reactivity";

const logger = createScopedLogger("notifications");

export type Notification = {
	id: string;
	title: string;
	message: string;
	timestamp: string;
	type: "movie" | "show" | "season" | "episode";
	severity: "success" | "warning" | "error";
	year?: number;
	duration?: number;
	imdb_id?: string;
	// TMDB's own id namespace has no separate "episode" root — an
	// episode/season row's tmdbId is the id of the show it belongs to, so
	// this is always safe to use for a `/details/media/{tmdbId}/{mediaType}`
	// link regardless of `type`. Shows/seasons/episodes are frequently
	// TVDB-only (no TMDB match at all) — tvdbId is the fallback for those,
	// linked via `?indexer=tvdb`.
	tmdbId?: string;
	tvdbId?: string;
	seasonNumber?: number;
	episodeNumber?: number;
	read: boolean;
	count: number;
	dedupeKey: string | null;
};

// Shape of a RivenNotification as returned by the GraphQL `notifications` subscription.
export type RivenNotificationPayload = {
	eventType: string;
	title?: string | null;
	fullTitle?: string | null;
	showTitle?: string | null;
	seasonNumber?: number | null;
	episodeNumber?: number | null;
	itemType?: string | null;
	year?: number | null;
	imdbId?: string | null;
	tmdbId?: string | null;
	tvdbId?: string | null;
	durationSeconds?: number | null;
	id?: number | null;
	streamCount?: number | null;
	count?: number | null;
	newItems?: number | null;
	error?: string | null;
};

const NOTIFICATIONS_SUBSCRIPTION = `subscription {
    notifications {
        eventType title fullTitle showTitle seasonNumber episodeNumber itemType year imdbId tmdbId tvdbId
        durationSeconds id streamCount count newItems error
    }
}`;

function mapItemType(
	raw?: string | null,
): "movie" | "show" | "season" | "episode" {
	switch (raw?.toLowerCase()) {
		case "movie":
			return "movie";
		case "show":
			return "show";
		case "season":
			return "season";
		case "episode":
			return "episode";
		default:
			return "movie";
	}
}

const pad = (n: number) => String(n).padStart(2, "0");

// An episode's or season's own title ("The Garden") doesn't say which show it
// belongs to, so name it in full when the backend sent the show along:
// "Bob's Burgers · S03E14 · The Garden" / "Bob's Burgers · Season 3".
function displayTitle(
	event: RivenNotificationPayload,
	fallback: string,
): string {
	const own = event.fullTitle ?? event.title ?? fallback;
	if (!event.showTitle) return own;
	const season = event.seasonNumber;
	const episode = event.episodeNumber;
	if (season != null && episode != null) {
		return `${event.showTitle} · S${pad(season)}E${pad(episode)} · ${own}`;
	}
	if (season != null) return `${event.showTitle} · Season ${season}`;
	return `${event.showTitle} · ${own}`;
}

// Errors always get their own notification — every error is distinct.
// Success/warning events are keyed by (eventType, item identity) so that
// the same item firing the same event multiple times updates a single entry.
function buildDedupeKey(
	eventType: string,
	event: RivenNotificationPayload,
): string | null {
	if (eventType.includes(".error")) return null;
	const identity = event.imdbId ?? event.title ?? null;
	return identity ? `${eventType}:${identity}` : null;
}

function rivenNotificationToNotification(
	event: RivenNotificationPayload,
): Omit<Notification, "id" | "read" | "count"> | null {
	const ts = new Date().toISOString();
	const dedupeKey = buildDedupeKey(event.eventType, event);

	switch (event.eventType) {
		case "riven.media-item.download.success":
			return {
				title: displayTitle(event, "Unknown"),
				message: `Download complete${event.year ? ` (${event.year})` : ""}`,
				severity: "success",
				timestamp: ts,
				type: mapItemType(event.itemType),
				year: event.year ?? undefined,
				duration: event.durationSeconds
					? Math.round(event.durationSeconds / 60)
					: undefined,
				imdb_id: event.imdbId ?? undefined,
				tmdbId: event.tmdbId ?? undefined,
				tvdbId: event.tvdbId ?? undefined,
				seasonNumber: event.seasonNumber ?? undefined,
				episodeNumber: event.episodeNumber ?? undefined,
				dedupeKey,
			};

		case "riven.media-item.scrape.success":
			return {
				title: displayTitle(event, "Unknown"),
				message: `Found ${event.streamCount ?? 0} stream(s)`,
				severity: "success",
				timestamp: ts,
				type: mapItemType(event.itemType),
				tmdbId: event.tmdbId ?? undefined,
				tvdbId: event.tvdbId ?? undefined,
				seasonNumber: event.seasonNumber ?? undefined,
				episodeNumber: event.episodeNumber ?? undefined,
				dedupeKey,
			};

		case "riven.media-item.index.success":
			return {
				title: displayTitle(event, "Unknown"),
				message: "Indexed successfully",
				severity: "success",
				timestamp: ts,
				type: mapItemType(event.itemType),
				tmdbId: event.tmdbId ?? undefined,
				tvdbId: event.tvdbId ?? undefined,
				seasonNumber: event.seasonNumber ?? undefined,
				episodeNumber: event.episodeNumber ?? undefined,
				dedupeKey,
			};

		case "riven.item-request.create.success":
			return {
				title: "Content request processed",
				message: `${event.newItems ?? 0} new item(s) added`,
				severity: "success",
				timestamp: ts,
				type: "movie",
				dedupeKey,
			};

		case "riven.media-item.download.error":
			return {
				title: displayTitle(event, "Download failed"),
				message: event.error ?? "An error occurred",
				severity: "error",
				timestamp: ts,
				type: mapItemType(event.itemType),
				tmdbId: event.tmdbId ?? undefined,
				tvdbId: event.tvdbId ?? undefined,
				seasonNumber: event.seasonNumber ?? undefined,
				episodeNumber: event.episodeNumber ?? undefined,
				dedupeKey: null,
			};

		case "riven.media-item.scrape.error":
			return {
				title: displayTitle(event, "Scrape failed"),
				message: event.error ?? "An error occurred",
				severity: "error",
				timestamp: ts,
				type: mapItemType(event.itemType),
				tmdbId: event.tmdbId ?? undefined,
				tvdbId: event.tvdbId ?? undefined,
				seasonNumber: event.seasonNumber ?? undefined,
				episodeNumber: event.episodeNumber ?? undefined,
				dedupeKey: null,
			};

		case "riven.media-item.scrape.error.no-new-streams":
			return {
				title: displayTitle(event, "No streams found"),
				message: "No new streams found",
				severity: "warning",
				timestamp: ts,
				type: mapItemType(event.itemType),
				tmdbId: event.tmdbId ?? undefined,
				tvdbId: event.tvdbId ?? undefined,
				seasonNumber: event.seasonNumber ?? undefined,
				episodeNumber: event.episodeNumber ?? undefined,
				dedupeKey,
			};

		default:
			return null;
	}
}

class NotificationStore {
	#notifications = $state<Notification[]>([]);
	#unreadCount = $state(0);
	#connectionStatus = $state<
		"connecting" | "connected" | "disconnected" | "error"
	>("disconnected");
	#unsubscribe: (() => void) | null = null;
	#eventListeners = new SvelteSet<(event: RivenNotificationPayload) => void>();
	#connectionRefs = 0;
	#reconnectAttempts = 0;
	#maxReconnectAttempts = 3;

	#pending: Array<Omit<Notification, "id" | "read" | "count">> = [];
	#flushHandle: number | null = null;
	// dedupeKey → notification id (fast merge lookup)
	#dedupeIndex = new Map<string, string>();
	// notification id → dedupeKey (fast cleanup on remove)
	#idToDedupeKey = new Map<string, string>();

	onBatchAdded: ((batch: readonly Notification[]) => void) | null = null;

	get notifications() {
		return this.#notifications;
	}

	get unreadCount() {
		return this.#unreadCount;
	}

	get connectionStatus() {
		return this.#connectionStatus;
	}

	add(notification: Omit<Notification, "id" | "read" | "count">) {
		this.#pending.push(notification);
		if (this.#flushHandle === null) {
			this.#flushHandle = requestAnimationFrame(() => {
				this.#flushHandle = null;
				this.#flush();
			});
		}
	}

	#flush() {
		const batch = this.#pending;
		if (batch.length === 0) return;
		this.#pending = [];

		const toastBatch: Notification[] = [];
		const newItems: Notification[] = [];

		for (const item of batch) {
			// Attempt dedup merge for keyed events.
			if (item.dedupeKey !== null) {
				const existingId = this.#dedupeIndex.get(item.dedupeKey);
				if (existingId) {
					const existing = this.#notifications.find((n) => n.id === existingId);
					if (existing) {
						existing.count++;
						existing.timestamp = item.timestamp;
						existing.message = item.message;
						if (!existing.tmdbId && item.tmdbId) existing.tmdbId = item.tmdbId;
						if (!existing.tvdbId && item.tvdbId) existing.tvdbId = item.tvdbId;
						if (existing.seasonNumber == null && item.seasonNumber != null) {
							existing.seasonNumber = item.seasonNumber;
						}
						if (existing.episodeNumber == null && item.episodeNumber != null) {
							existing.episodeNumber = item.episodeNumber;
						}
						if (existing.read) {
							existing.read = false;
							this.#unreadCount++;
						}
						toastBatch.push({ ...existing });
						continue;
					}
				}
			}

			// New entry.
			const notif: Notification = {
				...item,
				id: crypto.randomUUID(),
				read: false,
				count: 1,
			};
			newItems.push(notif);
			toastBatch.push(notif);

			if (notif.dedupeKey !== null) {
				this.#dedupeIndex.set(notif.dedupeKey, notif.id);
				this.#idToDedupeKey.set(notif.id, notif.dedupeKey);
			}
		}

		if (newItems.length > 0) {
			// Last-arrived item lands at index 0.
			this.#notifications = [...newItems.reverse(), ...this.#notifications];
			this.#unreadCount += newItems.length;
		}

		if (toastBatch.length > 0) {
			this.onBatchAdded?.(toastBatch);
		}
	}

	markAsRead(id: string) {
		const notification = this.#notifications.find((n) => n.id === id);
		if (notification && !notification.read) {
			notification.read = true;
			this.#unreadCount = Math.max(0, this.#unreadCount - 1);
		}
	}

	markAllAsRead() {
		for (const notification of this.#notifications) {
			notification.read = true;
		}
		this.#unreadCount = 0;
	}

	clear() {
		this.#notifications = [];
		this.#unreadCount = 0;
		this.#dedupeIndex.clear();
		this.#idToDedupeKey.clear();
	}

	remove(id: string) {
		const idx = this.#notifications.findIndex((n) => n.id === id);
		if (idx === -1) return;
		const wasUnread = !this.#notifications[idx].read;
		this.#notifications.splice(idx, 1);
		const key = this.#idToDedupeKey.get(id);
		if (key) {
			this.#dedupeIndex.delete(key);
			this.#idToDedupeKey.delete(id);
		}
		if (wasUnread) this.#unreadCount = Math.max(0, this.#unreadCount - 1);
	}

	#disconnectTransport() {
		this.#connectionStatus = "disconnected";
		if (this.#unsubscribe) {
			this.#unsubscribe();
			this.#unsubscribe = null;
		}
		if (this.#flushHandle !== null) {
			cancelAnimationFrame(this.#flushHandle);
			this.#flushHandle = null;
			if (this.#pending.length > 0) this.#flush();
		}
	}

	#connectTransport() {
		if (this.#unsubscribe) {
			return;
		}

		this.#connectionStatus = "connecting";

		this.#unsubscribe = gqlSubscribeClient<{
			notifications: RivenNotificationPayload;
		}>(NOTIFICATIONS_SUBSCRIPTION, undefined, {
			onConnected: () => {
				this.#connectionStatus = "connected";
				this.#reconnectAttempts = 0;
			},
			onDisconnected: () => {
				if (this.#connectionRefs > 0 && this.#connectionStatus !== "error") {
					this.#connectionStatus = "connecting";
				}
			},
			onData: (payload) => {
				this.#connectionStatus = "connected";
				this.#reconnectAttempts = 0;
				const event = payload.notifications;
				for (const listener of this.#eventListeners) {
					listener(event);
				}
				const mapped = rivenNotificationToNotification(event);
				if (mapped) {
					this.add(mapped);
				}
			},
			onError: (error) => {
				this.#reconnectAttempts += 1;

				if (this.#reconnectAttempts >= this.#maxReconnectAttempts) {
					logger.error("Notification subscription error:", error);
					this.#connectionStatus = "error";
					return;
				}

				this.#connectionStatus = "connecting";
				this.#disconnectTransport();
				const reconnectDelayMs = 5000 * this.#reconnectAttempts;
				setTimeout(() => {
					if (this.#connectionRefs > 0) {
						this.#connectTransport();
					}
				}, reconnectDelayMs);
			},
		});
	}

	connect() {
		this.#connectionRefs += 1;
		this.#connectTransport();
	}

	subscribe(callback: (event: RivenNotificationPayload) => void) {
		this.#eventListeners.add(callback);
		return () => {
			this.#eventListeners.delete(callback);
		};
	}

	disconnect() {
		this.#connectionRefs = Math.max(0, this.#connectionRefs - 1);

		if (this.#connectionRefs > 0) {
			return;
		}

		this.#disconnectTransport();
	}

	reconnect() {
		this.#disconnectTransport();
		if (this.#connectionRefs === 0) {
			this.#connectionRefs = 1;
		}
		this.#connectTransport();
	}
}

export const notificationStore = new NotificationStore();
