/**
 * Pure builders and formatters for a media item's lifecycle timeline.
 *
 * Combines permanent `media_items` + `filesystem_entries` timestamps with
 * recent `activity_events` rows (90-day retention) so both newly requested items
 * and older library items display complete Added -> Indexed -> Scraped -> Downloaded
 * milestones alongside detailed pipeline history and upcoming release waits.
 */

export type TimelineMilestoneKey = "added" | "indexed" | "scraped" | "downloaded";

export type TimelineEntryKind =
	| "ADDED"
	| "INDEXED"
	| "REQUESTED"
	| "SCRAPED"
	| "NO_RELEASES"
	| "SCRAPE_FAILED"
	| "DOWNLOADED"
	| "DOWNLOAD_FAILED"
	| "INDEX_FAILED"
	| "WAITING_RELEASE";

export type TimelineTone = "info" | "accent" | "success" | "warning" | "danger";

export type WaitingReleaseKind = "streaming" | "theatrical" | "air" | "next_episode";

export interface TimelineFilesystemEntry {
	id?: number | null;
	entryType?: string | null;
	createdAt?: string | null;
	provider?: string | null;
	plugin?: string | null;
	originalFilename?: string | null;
}

export interface TimelineEpisodeSnapshot {
	episodeNumber?: number | null;
	state?: string | null;
	airedAt?: string | null;
	airedAtUtc?: string | null;
	scrapedAt?: string | null;
	filesystemEntries?: TimelineFilesystemEntry[] | null;
}

export interface TimelineSeasonSnapshot {
	seasonNumber?: number | null;
	state?: string | null;
	airedAt?: string | null;
	scrapedAt?: string | null;
	episodes?: TimelineEpisodeSnapshot[] | null;
}

export interface TimelineItemSnapshot {
	id: number;
	itemType?: string | null;
	state?: string | null;
	isRequested?: boolean | null;
	createdAt?: string | null;
	updatedAt?: string | null;
	indexedAt?: string | null;
	scrapedAt?: string | null;
	scrapedTimes?: number | null;
	addedBy?: string | null;
	airedAt?: string | null;
	airedAtUtc?: string | null;
	streamingAt?: string | null;
	filesystemEntries?: TimelineFilesystemEntry[] | null;
	seasons?: TimelineSeasonSnapshot[] | null;
}

export interface TimelineActivityInput {
	id: number | string;
	at: string;
	kind: string;
	seasonNumber?: number | null;
	episodeNumber?: number | null;
	detail?: string | null;
}

export interface TimelineMilestone {
	key: TimelineMilestoneKey;
	label: string;
	at: string | null;
	detail: string | null;
	reached: boolean;
}

export interface TimelineEntry {
	id: string;
	at: string;
	kind: TimelineEntryKind;
	label: string;
	detail: string | null;
	episodeTag: string | null;
	tone: TimelineTone;
	synthetic: boolean;
	dateOnly?: boolean;
}

export interface TimelineWaitingRelease {
	kind: WaitingReleaseKind;
	label: string;
	detail: string;
	date: string | null;
	dateOnly: boolean;
	episodeTag: string | null;
}

export interface ItemTimelineModel {
	milestones: TimelineMilestone[];
	entries: TimelineEntry[];
	waitingRelease: TimelineWaitingRelease | null;
	timeToFirstFile: string | null;
	mediaFileCount: number;
}

const MATCH_WINDOW_MS = 120_000;
const DATE_ONLY_RE = /^(\d{4})-(\d{2})-(\d{2})$/;

const LIFECYCLE_ORDER: Record<TimelineEntryKind, number> = {
	WAITING_RELEASE: 8,
	DOWNLOADED: 7,
	DOWNLOAD_FAILED: 6,
	SCRAPED: 5,
	NO_RELEASES: 4,
	SCRAPE_FAILED: 3,
	INDEXED: 2,
	INDEX_FAILED: 2,
	REQUESTED: 1,
	ADDED: 0,
};

const ACTIVITY_META: Record<
	Exclude<TimelineEntryKind, "ADDED" | "INDEXED">,
	{ label: string; tone: TimelineTone }
> = {
	REQUESTED: { label: "Requested", tone: "info" },
	SCRAPED: { label: "Scraped", tone: "accent" },
	NO_RELEASES: { label: "No releases", tone: "warning" },
	SCRAPE_FAILED: { label: "Scrape failed", tone: "danger" },
	DOWNLOADED: { label: "Downloaded", tone: "success" },
	DOWNLOAD_FAILED: { label: "Download failed", tone: "danger" },
	INDEX_FAILED: { label: "Lookup failed", tone: "danger" },
	WAITING_RELEASE: { label: "Waiting for release", tone: "info" },
};

function parseDateOnlyUtcMs(dateStr: string | null | undefined): number | null {
	if (!dateStr) return null;
	const match = DATE_ONLY_RE.exec(dateStr.trim());
	if (!match) return null;
	const year = Number(match[1]);
	const month = Number(match[2]);
	const day = Number(match[3]);
	const ms = Date.UTC(year, month - 1, day);
	const check = new Date(ms);
	if (
		check.getUTCFullYear() !== year ||
		check.getUTCMonth() !== month - 1 ||
		check.getUTCDate() !== day
	) {
		return null;
	}
	return ms;
}

function parseMs(iso: string | null | undefined): number | null {
	if (!iso) return null;
	const dateOnlyMs = parseDateOnlyUtcMs(iso);
	if (dateOnlyMs != null) return dateOnlyMs;
	const ms = new Date(iso).getTime();
	return Number.isFinite(ms) ? ms : null;
}

export function formatEpisodeTag(
	seasonNumber: number | null | undefined,
	episodeNumber: number | null | undefined,
): string | null {
	if (seasonNumber == null) return null;
	const s = `S${String(seasonNumber).padStart(2, "0")}`;
	return episodeNumber == null
		? s
		: `${s}E${String(episodeNumber).padStart(2, "0")}`;
}

/** Format an elapsed span between two ISO timestamps (`< 1s`, `45s`, `3m 12s`, `2h 15m`, `4d 3h`). */
export function formatTimelineDuration(
	startIso: string | null | undefined,
	endIso: string | null | undefined,
): string | null {
	const start = parseMs(startIso);
	const end = parseMs(endIso);
	if (start == null || end == null || end < start) return null;

	const totalSeconds = Math.floor((end - start) / 1000);
	if (totalSeconds < 1) return "< 1s";
	if (totalSeconds < 60) return `${totalSeconds}s`;

	const totalMinutes = Math.floor(totalSeconds / 60);
	const seconds = totalSeconds % 60;
	if (totalMinutes < 60) {
		return seconds > 0 ? `${totalMinutes}m ${seconds}s` : `${totalMinutes}m`;
	}

	const totalHours = Math.floor(totalMinutes / 60);
	const minutes = totalMinutes % 60;
	if (totalHours < 24) {
		return minutes > 0 ? `${totalHours}h ${minutes}m` : `${totalHours}h`;
	}

	const days = Math.floor(totalHours / 24);
	const hours = totalHours % 24;
	return hours > 0 ? `${days}d ${hours}h` : `${days}d`;
}

/** Compact local date/time label for milestone nodes and timeline rows. */
export function formatTimelineTimestamp(
	iso: string | null | undefined,
	options?: { dateOnly?: boolean; nowMs?: number },
): string {
	const dateOnly = options?.dateOnly ?? Boolean(iso && DATE_ONLY_RE.test(iso.trim()));
	const ms = parseMs(iso);
	if (ms == null) return "Pending";
	const date = new Date(ms);
	const refYear = new Date(options?.nowMs ?? Date.now()).getUTCFullYear();
	if (dateOnly) {
		const sameYear = date.getUTCFullYear() === refYear;
		return date.toLocaleDateString(undefined, {
			timeZone: "UTC",
			month: "short",
			day: "numeric",
			...(sameYear ? {} : { year: "numeric" }),
		});
	}
	const localRefYear = new Date(options?.nowMs ?? Date.now()).getFullYear();
	const sameYear = date.getFullYear() === localRefYear;
	return date.toLocaleString(undefined, {
		month: "short",
		day: "numeric",
		...(sameYear ? {} : { year: "numeric" }),
		hour: "2-digit",
		minute: "2-digit",
	});
}

function formatCalendarDate(dateStr: string, nowMs: number): string {
	return formatTimelineTimestamp(dateStr, { dateOnly: true, nowMs });
}

function collectMediaDownloads(item: TimelineItemSnapshot) {
	const files: Array<{
		createdAt: string;
		ms: number;
		provider: string | null;
		originalFilename: string | null;
		episodeTag: string | null;
	}> = [];

	const pushEntries = (
		entries: TimelineFilesystemEntry[] | null | undefined,
		episodeTag: string | null,
	) => {
		for (const entry of entries ?? []) {
			if (entry.entryType && entry.entryType.toLowerCase() !== "media") continue;
			const ms = parseMs(entry.createdAt);
			if (ms == null || !entry.createdAt) continue;
			files.push({
				createdAt: entry.createdAt,
				ms,
				provider: entry.provider ?? entry.plugin ?? null,
				originalFilename: entry.originalFilename ?? null,
				episodeTag,
			});
		}
	};

	pushEntries(item.filesystemEntries, null);
	for (const season of item.seasons ?? []) {
		for (const ep of season.episodes ?? []) {
			pushEntries(
				ep.filesystemEntries,
				formatEpisodeTag(season.seasonNumber, ep.episodeNumber),
			);
		}
	}

	files.sort((a, b) => a.ms - b.ms);
	return files;
}

function findLatestScrapeAt(
	item: TimelineItemSnapshot,
	events: TimelineActivityInput[],
): string | null {
	let bestIso: string | null = null;
	let bestMs = -Infinity;

	const consider = (iso: string | null | undefined) => {
		const ms = parseMs(iso);
		if (ms != null && ms > bestMs && iso) {
			bestMs = ms;
			bestIso = iso;
		}
	};

	consider(item.scrapedAt);
	for (const season of item.seasons ?? []) {
		consider(season.scrapedAt);
		for (const ep of season.episodes ?? []) {
			consider(ep.scrapedAt);
		}
	}
	for (const ev of events) {
		if (
			ev.kind === "SCRAPED" ||
			ev.kind === "NO_RELEASES" ||
			ev.kind === "SCRAPE_FAILED"
		) {
			consider(ev.at);
		}
	}

	return bestIso;
}

function hasEventNear(
	events: TimelineActivityInput[],
	kinds: string[],
	targetIso: string,
	windowMs = MATCH_WINDOW_MS,
): boolean {
	const targetMs = parseMs(targetIso);
	if (targetMs == null) return false;
	return events.some((ev) => {
		if (!kinds.includes(ev.kind)) return false;
		const evMs = parseMs(ev.at);
		return evMs != null && Math.abs(evMs - targetMs) <= windowMs;
	});
}

function isFutureDate(
	iso: string | null | undefined,
	nowMs: number,
): boolean {
	const ms = parseMs(iso);
	return ms != null && ms > nowMs;
}

function findNextUnreleasedEpisode(
	seasons: TimelineSeasonSnapshot[] | null | undefined,
	nowMs: number,
): {
	date: string;
	dateOnly: boolean;
	ms: number;
	episodeTag: string | null;
} | null {
	const allSeasons = seasons ?? [];
	const regularSeasons = allSeasons.filter((s) => (s.seasonNumber ?? 0) !== 0);
	const candidateSeasons = regularSeasons.length > 0 ? regularSeasons : allSeasons;

	let earliest: {
		date: string;
		dateOnly: boolean;
		ms: number;
		episodeTag: string | null;
	} | null = null;

	for (const season of candidateSeasons) {
		for (const ep of season.episodes ?? []) {
			const rawDate = ep.airedAtUtc ?? ep.airedAt;
			if (!rawDate) continue;
			const dateOnly = !ep.airedAtUtc && DATE_ONLY_RE.test(rawDate.trim());
			const ms = parseMs(rawDate);
			if (ms == null) continue;
			const epState = ep.state?.toUpperCase() ?? "";
			const isWaiting = ms > nowMs || epState === "UNRELEASED";
			if (!isWaiting) continue;
			if (!earliest || ms < earliest.ms) {
				earliest = {
					date: rawDate,
					dateOnly,
					ms,
					episodeTag: formatEpisodeTag(season.seasonNumber, ep.episodeNumber),
				};
			}
		}
	}

	return earliest;
}

function resolveWaitingRelease(
	item: TimelineItemSnapshot,
	nowMs: number,
): TimelineWaitingRelease | null {
	const state = item.state?.toUpperCase() ?? "";
	if (state === "COMPLETED" || state === "PAUSED") {
		return null;
	}

	const itemType =
		item.itemType?.toUpperCase() ??
		((item.seasons?.length ?? 0) > 0 ? "SHOW" : "MOVIE");

	if (itemType === "MOVIE") {
		if (isFutureDate(item.streamingAt, nowMs) && item.streamingAt) {
			const streamingLabel = formatCalendarDate(item.streamingAt, nowMs);
			const theatricalPast =
				item.airedAt &&
				parseMs(item.airedAt) != null &&
				!isFutureDate(item.airedAt, nowMs);
			const detail = theatricalPast && item.airedAt
				? `Streaming release scheduled for ${streamingLabel} (theatrical ${formatCalendarDate(item.airedAt, nowMs)})`
				: `Streaming release scheduled for ${streamingLabel}`;
			return {
				kind: "streaming",
				label: "Waiting for streaming release",
				detail,
				date: item.streamingAt,
				dateOnly: true,
				episodeTag: null,
			};
		}

		if (state === "UNRELEASED" || isFutureDate(item.airedAt, nowMs)) {
			if (isFutureDate(item.airedAt, nowMs) && item.airedAt) {
				const releaseLabel = formatCalendarDate(item.airedAt, nowMs);
				return {
					kind: "theatrical",
					label: "Waiting to be released",
					detail: `Release scheduled for ${releaseLabel}`,
					date: item.airedAt,
					dateOnly: true,
					episodeTag: null,
				};
			}
			return {
				kind: "theatrical",
				label: "Waiting to be released",
				detail: "Release date TBA — Riven will search once a release date is set",
				date: null,
				dateOnly: true,
				episodeTag: null,
			};
		}

		return null;
	}

	// Shows, seasons, episodes
	const nextEp = findNextUnreleasedEpisode(item.seasons, nowMs);
	const itemReleaseRaw = item.airedAtUtc ?? item.airedAt;
	const itemReleaseDateOnly = !item.airedAtUtc && Boolean(item.airedAt);

	if (state === "UNRELEASED") {
		const targetDate = nextEp?.date ?? (itemReleaseRaw && isFutureDate(itemReleaseRaw, nowMs) ? itemReleaseRaw : itemReleaseRaw ?? null);
		const targetDateOnly = nextEp ? nextEp.dateOnly : itemReleaseDateOnly;
		const formatted = targetDate
			? formatTimelineTimestamp(targetDate, { dateOnly: targetDateOnly, nowMs })
			: null;
		return {
			kind: "air",
			label: "Waiting to air",
			detail: formatted
				? `Airs ${formatted} — Riven will search once released`
				: "Air date TBA — Riven will check periodically for updates",
			date: targetDate,
			dateOnly: targetDateOnly,
			episodeTag: nextEp?.episodeTag ?? null,
		};
	}

	if (nextEp && (parseMs(nextEp.date) ?? 0) > nowMs) {
		const formatted = formatTimelineTimestamp(nextEp.date, {
			dateOnly: nextEp.dateOnly,
			nowMs,
		});
		const prefix = nextEp.episodeTag ? `${nextEp.episodeTag} airs` : "Next episode airs";
		return {
			kind: "next_episode",
			label: "Waiting for next episode",
			detail: `${prefix} ${formatted}`,
			date: nextEp.date,
			dateOnly: nextEp.dateOnly,
			episodeTag: nextEp.episodeTag,
		};
	}

	if (itemReleaseRaw && isFutureDate(itemReleaseRaw, nowMs)) {
		const formatted = formatTimelineTimestamp(itemReleaseRaw, {
			dateOnly: itemReleaseDateOnly,
			nowMs,
		});
		return {
			kind: "air",
			label: "Waiting to air",
			detail: `Airs ${formatted} — Riven will search once released`,
			date: itemReleaseRaw,
			dateOnly: itemReleaseDateOnly,
			episodeTag: null,
		};
	}

	return null;
}

/** Build permanent lifecycle milestones and a sorted (newest-first) event feed. */
export function buildItemTimeline(
	item: TimelineItemSnapshot,
	events: TimelineActivityInput[] = [],
	nowMs = Date.now(),
): ItemTimelineModel {
	const mediaFiles = collectMediaDownloads(item);
	const earliestDownload = mediaFiles[0] ?? null;
	const latestDownload =
		mediaFiles.length > 0 ? mediaFiles[mediaFiles.length - 1] : null;
	const latestScrapedAt = findLatestScrapeAt(item, events);
	const scrapedCount = item.scrapedTimes ?? 0;
	const scrapedReached = parseMs(latestScrapedAt) != null;
	const waitingRelease = resolveWaitingRelease(item, nowMs);

	let scrapedDetail: string | null = null;
	if (scrapedCount > 1) {
		scrapedDetail = `${scrapedCount} attempts`;
	} else if (scrapedCount === 1) {
		scrapedDetail = "1 attempt";
	} else if (!scrapedReached && waitingRelease) {
		scrapedDetail = waitingRelease.date
			? `After ${formatTimelineTimestamp(waitingRelease.date, {
					dateOnly: waitingRelease.dateOnly,
					nowMs,
				})}`
			: "Release date TBA";
	}

	const milestones: TimelineMilestone[] = [
		{
			key: "added",
			label: "Added",
			at: item.createdAt ?? null,
			detail: item.addedBy ? `by ${item.addedBy}` : null,
			reached: parseMs(item.createdAt) != null,
		},
		{
			key: "indexed",
			label: "Indexed",
			at: item.indexedAt ?? null,
			detail: null,
			reached: parseMs(item.indexedAt) != null,
		},
		{
			key: "scraped",
			label: "Scraped",
			at: latestScrapedAt,
			detail: scrapedDetail,
			reached: scrapedReached,
		},
		{
			key: "downloaded",
			label: "Downloaded",
			at: latestDownload?.createdAt ?? null,
			detail:
				mediaFiles.length > 1
					? `${mediaFiles.length} files`
					: (latestDownload?.provider ?? null),
			reached: mediaFiles.length > 0,
		},
	];

	const entries: TimelineEntry[] = [];

	for (const ev of events) {
		if (parseMs(ev.at) == null) continue;
		const known =
			ev.kind in ACTIVITY_META
				? (ev.kind as Exclude<TimelineEntryKind, "ADDED" | "INDEXED">)
				: "SCRAPED";
		const meta = ACTIVITY_META[known];
		entries.push({
			id: `act-${ev.id}`,
			at: ev.at,
			kind: known,
			label: meta.label,
			detail: ev.detail ?? null,
			episodeTag: formatEpisodeTag(ev.seasonNumber, ev.episodeNumber),
			tone: meta.tone,
			synthetic: false,
		});
	}

	if (
		item.createdAt &&
		parseMs(item.createdAt) != null &&
		!hasEventNear(events, ["REQUESTED"], item.createdAt)
	) {
		entries.push({
			id: "ms-added",
			at: item.createdAt,
			kind: "ADDED",
			label: "Added",
			detail: item.addedBy ? `by ${item.addedBy}` : null,
			episodeTag: null,
			tone: "info",
			synthetic: true,
		});
	}

	if (item.indexedAt && parseMs(item.indexedAt) != null) {
		entries.push({
			id: "ms-indexed",
			at: item.indexedAt,
			kind: "INDEXED",
			label: "Indexed",
			detail: "Metadata synced",
			episodeTag: null,
			tone: "info",
			synthetic: true,
		});
	}

	if (
		latestScrapedAt &&
		!hasEventNear(
			events,
			["SCRAPED", "NO_RELEASES", "SCRAPE_FAILED"],
			latestScrapedAt,
		)
	) {
		entries.push({
			id: "ms-scraped",
			at: latestScrapedAt,
			kind: "SCRAPED",
			label: "Scraped",
			detail:
				scrapedCount > 0
					? `${scrapedCount} ${scrapedCount === 1 ? "attempt" : "attempts"}`
					: null,
			episodeTag: null,
			tone: "accent",
			synthetic: true,
		});
	}

	if (
		latestDownload &&
		!hasEventNear(events, ["DOWNLOADED"], latestDownload.createdAt)
	) {
		const parts: string[] = [];
		if (latestDownload.provider) {
			parts.push(`via ${latestDownload.provider}`);
		}
		if (mediaFiles.length > 1) {
			parts.push(`${mediaFiles.length} files linked`);
		} else if (latestDownload.originalFilename) {
			parts.push(latestDownload.originalFilename);
		}
		entries.push({
			id: "ms-downloaded",
			at: latestDownload.createdAt,
			kind: "DOWNLOADED",
			label: "Downloaded",
			detail: parts.length > 0 ? parts.join(" • ") : "File linked",
			episodeTag: latestDownload.episodeTag,
			tone: "success",
			synthetic: true,
		});
	}

	if (waitingRelease?.date && parseMs(waitingRelease.date) != null) {
		entries.push({
			id: "ms-waiting-release",
			at: waitingRelease.date,
			kind: "WAITING_RELEASE",
			label: waitingRelease.label,
			detail: waitingRelease.detail,
			episodeTag: waitingRelease.episodeTag,
			tone: "info",
			synthetic: true,
			dateOnly: waitingRelease.dateOnly,
		});
	}

	entries.sort((a, b) => {
		const diff = (parseMs(b.at) ?? 0) - (parseMs(a.at) ?? 0);
		if (diff !== 0) return diff;
		return LIFECYCLE_ORDER[b.kind] - LIFECYCLE_ORDER[a.kind];
	});

	return {
		milestones,
		entries,
		waitingRelease,
		timeToFirstFile: formatTimelineDuration(
			item.createdAt,
			earliestDownload?.createdAt ?? null,
		),
		mediaFileCount: mediaFiles.length,
	};
}
