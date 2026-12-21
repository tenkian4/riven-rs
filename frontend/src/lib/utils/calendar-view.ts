/**
 * Pure data normalization, filtering, grid construction, and iCal export
 * helpers for the revamped Calendar page.
 */

export type CalendarReleaseKind =
	| "movie"
	| "streaming"
	| "episode"
	| "show"
	| "season";

export type CalendarReleaseStatus = "ready" | "upcoming" | "missed";
export type CalendarStatusFilter = "all" | CalendarReleaseStatus;
export type CalendarViewMode = "month" | "week" | "agenda";

export interface CalendarApiEntry {
	itemId: number;
	showTitle: string;
	episodeTitle?: string | null;
	itemType: string;
	airedAt?: string | null;
	airedAtUtc?: string | null;
	streamingAt?: string | null;
	season?: number | null;
	episode?: number | null;
	tmdbId?: string | null;
	tvdbId?: string | null;
	posterPath?: string | null;
	network?: string | null;
	lastState: string;
}

export interface CalendarDisplayEvent {
	id: string;
	itemId: number;
	showTitle: string;
	episodeTitle: string | null;
	itemType: string;
	releaseKind: CalendarReleaseKind;
	dateKey: string;
	airedAtUtc: string | null;
	theatricalDateKey: string | null;
	streamingDateKey: string | null;
	season: number | null;
	episode: number | null;
	episodeCode: string | null;
	tmdbId: string | null;
	tvdbId: string | null;
	posterPath: string | null;
	network: string | null;
	lastState: string;
	status: CalendarReleaseStatus;
	subtitle: string;
	compactLabel: string;
}

export interface CalendarMonthSummary {
	upcoming: number;
	ready: number;
	missed: number;
	total: number;
}

export interface CalendarGridCell {
	dateKey: string;
	year: number;
	month: number;
	day: number;
	isCurrentMonth: boolean;
	isToday: boolean;
}

const ISO_DATE_PREFIX_RE = /^(\d{4})-(\d{2})-(\d{2})/;

const KIND_ORDER: Record<CalendarReleaseKind, number> = {
	streaming: 0,
	movie: 1,
	show: 2,
	season: 3,
	episode: 4,
};

export function extractIsoDateKey(
	value: string | null | undefined,
): string | null {
	if (!value) return null;
	const match = ISO_DATE_PREFIX_RE.exec(value.trim());
	if (!match) return null;
	return `${match[1]}-${match[2]}-${match[3]}`;
}

export function formatEpisodeCode(
	season: number | null | undefined,
	episode: number | null | undefined,
): string | null {
	if (season == null) return null;
	const s = `S${String(season).padStart(2, "0")}`;
	return episode == null ? s : `${s}E${String(episode).padStart(2, "0")}`;
}

export function resolveEventStatus(
	dateKey: string,
	todayKey: string,
	lastState: string,
): CalendarReleaseStatus {
	if (lastState === "Completed") return "ready";
	if (dateKey < todayKey && lastState !== "Paused") return "missed";
	return "upcoming";
}

function buildMovieSubtitle(
	releaseKind: "movie" | "streaming",
	theatricalKey: string | null,
	streamingKey: string | null,
): string {
	if (releaseKind === "streaming") {
		return theatricalKey && theatricalKey !== streamingKey
			? `Digital / Streaming · Theatrical ${theatricalKey}`
			: "Digital / Streaming Release";
	}
	return streamingKey && streamingKey !== theatricalKey
		? `Theatrical · Streaming ${streamingKey}`
		: "Theatrical Release";
}

/**
 * Expand raw GraphQL calendar entries into renderable calendar events.
 * Movies emit both Theatrical (`airedAt`) and Streaming (`streamingAt`) events
 * whenever each date is present.
 */
export function normalizeCalendarEvents(
	rows: CalendarApiEntry[],
	todayKey: string,
): CalendarDisplayEvent[] {
	const out: CalendarDisplayEvent[] = [];
	const seenIds = new Set<string>();

	for (const row of rows) {
		const theatricalKey = extractIsoDateKey(row.airedAt);
		const streamingKey = extractIsoDateKey(row.streamingAt);
		const episodeCode = formatEpisodeCode(row.season, row.episode);
		const rawType = row.itemType.toLowerCase();

		const pushEvent = (
			dateKey: string,
			releaseKind: CalendarReleaseKind,
		) => {
			const id = `${row.itemId}:${releaseKind}:${dateKey}`;
			if (seenIds.has(id)) return;
			seenIds.add(id);

			const status = resolveEventStatus(dateKey, todayKey, row.lastState);
			let subtitle: string;
			let compactLabel: string;

			if (releaseKind === "streaming") {
				subtitle = buildMovieSubtitle("streaming", theatricalKey, streamingKey);
				compactLabel = `${row.showTitle} · Streaming`;
			} else if (releaseKind === "movie") {
				subtitle = buildMovieSubtitle("movie", theatricalKey, streamingKey);
				compactLabel = row.showTitle;
			} else if (releaseKind === "episode") {
				const parts = [episodeCode, row.episodeTitle].filter(Boolean);
				subtitle = parts.join(" · ") || "Episode";
				compactLabel = episodeCode
					? `${row.showTitle} ${episodeCode}`
					: row.showTitle;
			} else if (releaseKind === "season") {
				subtitle = row.season != null ? `Season ${row.season}` : "Season";
				compactLabel = episodeCode
					? `${row.showTitle} ${episodeCode}`
					: row.showTitle;
			} else {
				subtitle = "Series Premiere";
				compactLabel = row.showTitle;
			}

			out.push({
				id,
				itemId: row.itemId,
				showTitle: row.showTitle,
				episodeTitle: row.episodeTitle ?? null,
				itemType: rawType,
				releaseKind,
				dateKey,
				airedAtUtc: row.airedAtUtc ?? null,
				theatricalDateKey: theatricalKey,
				streamingDateKey: streamingKey,
				season: row.season ?? null,
				episode: row.episode ?? null,
				episodeCode,
				tmdbId: row.tmdbId ?? null,
				tvdbId: row.tvdbId ?? null,
				posterPath: row.posterPath ?? null,
				network: row.network ?? null,
				lastState: row.lastState,
				status,
				subtitle,
				compactLabel,
			});
		};

		if (rawType === "movie") {
			if (theatricalKey) pushEvent(theatricalKey, "movie");
			if (streamingKey) pushEvent(streamingKey, "streaming");
		} else if (theatricalKey) {
			const kind: CalendarReleaseKind =
				rawType === "episode" || rawType === "show" || rawType === "season"
					? rawType
					: "episode";
			pushEvent(theatricalKey, kind);
		}
	}

	out.sort((a, b) => {
		const dateCmp = a.dateKey.localeCompare(b.dateKey);
		if (dateCmp !== 0) return dateCmp;
		const kindCmp = KIND_ORDER[a.releaseKind] - KIND_ORDER[b.releaseKind];
		if (kindCmp !== 0) return kindCmp;
		const titleCmp = a.showTitle.localeCompare(b.showTitle);
		if (titleCmp !== 0) return titleCmp;
		const sCmp = (a.season ?? 0) - (b.season ?? 0);
		if (sCmp !== 0) return sCmp;
		return (a.episode ?? 0) - (b.episode ?? 0);
	});

	return out;
}

export function filterCalendarEvents(
	events: CalendarDisplayEvent[],
	options: {
		enabledKinds: Record<CalendarReleaseKind, boolean>;
		status: CalendarStatusFilter;
		query: string;
	},
): CalendarDisplayEvent[] {
	const needle = options.query.trim().toLowerCase();
	return events.filter((ev) => {
		if (options.enabledKinds[ev.releaseKind] === false) return false;
		if (options.status !== "all" && ev.status !== options.status) return false;
		if (needle) {
			const haystack = [
				ev.showTitle,
				ev.episodeTitle ?? "",
				ev.episodeCode ?? "",
				ev.network ?? "",
			]
				.join(" ")
				.toLowerCase();
			if (!haystack.includes(needle)) return false;
		}
		return true;
	});
}

export function summarizeMonthEvents(
	events: CalendarDisplayEvent[],
	year: number,
	month: number,
): CalendarMonthSummary {
	const prefix = `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-`;
	let upcoming = 0;
	let ready = 0;
	let missed = 0;

	for (const ev of events) {
		if (!ev.dateKey.startsWith(prefix)) continue;
		if (ev.status === "ready") ready += 1;
		else if (ev.status === "missed") missed += 1;
		else upcoming += 1;
	}

	return {
		upcoming,
		ready,
		missed,
		total: upcoming + ready + missed,
	};
}

function makeCell(date: Date, activeMonth: number, todayKey: string): CalendarGridCell {
	const year = date.getUTCFullYear();
	const month = date.getUTCMonth() + 1;
	const day = date.getUTCDate();
	const dateKey = `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
	return {
		dateKey,
		year,
		month,
		day,
		isCurrentMonth: month === activeMonth,
		isToday: dateKey === todayKey,
	};
}

/** Build the 35- or 42-cell Sunday-first grid for `(year, month)` (`month` is 1-based). */
export function buildMonthGridCells(
	year: number,
	month: number,
	todayKey: string,
): CalendarGridCell[] {
	const first = new Date(Date.UTC(year, month - 1, 1));
	const last = new Date(Date.UTC(year, month, 0));
	const startOffset = first.getUTCDay();
	const totalDays = startOffset + last.getUTCDate() + (6 - last.getUTCDay());
	const cellCount = Math.ceil(totalDays / 7) * 7;

	const cells: CalendarGridCell[] = [];
	for (let i = 0; i < cellCount; i++) {
		const d = new Date(Date.UTC(year, month - 1, 1 + i - startOffset));
		cells.push(makeCell(d, month, todayKey));
	}
	return cells;
}

/** Build the 7 Sunday-through-Saturday cells containing `(year, month, day)`. */
export function buildWeekGridCells(
	year: number,
	month: number,
	day: number,
	todayKey: string,
): CalendarGridCell[] {
	const anchor = new Date(Date.UTC(year, month - 1, day));
	const startOffset = anchor.getUTCDay();
	const cells: CalendarGridCell[] = [];
	for (let i = 0; i < 7; i++) {
		const d = new Date(Date.UTC(year, month - 1, day + i - startOffset));
		cells.push(makeCell(d, month, todayKey));
	}
	return cells;
}

export function formatLocalAirTime(
	airedAtUtc: string | null | undefined,
): string | null {
	if (!airedAtUtc) return null;
	const dt = new Date(airedAtUtc);
	if (!Number.isFinite(dt.getTime())) return null;
	return dt.toLocaleTimeString(undefined, {
		hour: "numeric",
		minute: "2-digit",
	});
}

function escapeIcsText(value: string): string {
	return value
		.replace(/\\/g, "\\\\")
		.replace(/;/g, "\\;")
		.replace(/,/g, "\\,")
		.replace(/\r?\n/g, "\\n");
}

/** Build an RFC 5545 `.ics` file for exporting the displayed release schedule. */
export function buildCalendarIcs(events: CalendarDisplayEvent[]): string {
	const lines = [
		"BEGIN:VCALENDAR",
		"VERSION:2.0",
		"PRODID:-//Riven//Release Calendar//EN",
		"CALSCALE:GREGORIAN",
		"X-WR-CALNAME:Riven Releases",
	];

	for (const ev of events) {
		const dt = ev.dateKey.replace(/-/g, "");
		const summary =
			ev.releaseKind === "streaming"
				? `${ev.showTitle} (Streaming)`
				: ev.releaseKind === "movie"
					? `${ev.showTitle} (Theatrical)`
					: ev.episodeCode
						? `${ev.showTitle} - ${ev.episodeCode}${ev.episodeTitle ? `: ${ev.episodeTitle}` : ""}`
						: ev.showTitle;

		lines.push(
			"BEGIN:VEVENT",
			`UID:${ev.id}@riven`,
			`DTSTART;VALUE=DATE:${dt}`,
			`DTEND;VALUE=DATE:${dt}`,
			`SUMMARY:${escapeIcsText(summary)}`,
			`DESCRIPTION:${escapeIcsText(`${ev.subtitle} (${ev.lastState})`)}`,
			"END:VEVENT",
		);
	}

	lines.push("END:VCALENDAR", "");
	return lines.join("\r\n");
}
