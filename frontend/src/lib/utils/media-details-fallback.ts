import type {
	EpisodeSummary,
	ExternalId,
	Genre,
	MediaDetails,
	SeasonSummary,
} from "#lib/gql/schema.js";

/** Subset of `mediaItemFullBy*` fields needed to reconstruct a title view when TMDB/TVDB fails. */
export interface RivenFallbackEpisode {
	id: number;
	title?: string | null;
	episodeNumber?: number | null;
	absoluteNumber?: number | null;
	runtime?: number | null;
	airedAt?: string | null;
	state?: string | null;
}

export interface RivenFallbackSeason {
	id: number;
	title?: string | null;
	seasonNumber?: number | null;
	state?: string | null;
	isRequested?: boolean | null;
	episodes?: RivenFallbackEpisode[] | null;
}

export interface RivenFallbackItem {
	id: number;
	title?: string | null;
	fullTitle?: string | null;
	state?: string | null;
	imdbId?: string | null;
	tmdbId?: string | null;
	tvdbId?: string | null;
	posterPath?: string | null;
	airedAt?: string | null;
	year?: number | null;
	genres?: unknown;
	runtime?: number | null;
	language?: string | null;
	country?: string | null;
	contentRating?: string | null;
	showStatus?: string | null;
	addedBy?: string | null;
	seasons?: RivenFallbackSeason[] | null;
}

/** Whether an upstream metadata error specifically indicates a missing / deleted title (HTTP 404). */
export function isUpstreamNotFoundError(err: unknown): boolean {
	const message =
		err instanceof Error ? err.message : typeof err === "string" ? err : "";
	const lower = message.toLowerCase();
	return (
		lower.includes("404 not found") ||
		lower.includes("status 404") ||
		lower.includes("could not be found") ||
		lower.includes('"status_code":34')
	);
}

/** Format a runtime in whole minutes (e.g. `119` -> `"1h 59m"`), matching backend formatting. */
export function formatMinutesRuntime(
	minutes: number | null | undefined,
): string | null {
	if (minutes == null || !Number.isFinite(minutes) || minutes <= 0) {
		return null;
	}
	const whole = Math.round(minutes);
	const hours = Math.floor(whole / 60);
	const mins = whole % 60;
	if (hours > 0 && mins > 0) return `${hours}h ${mins}m`;
	if (hours > 0) return `${hours}h`;
	return `${mins}m`;
}

function toPositiveInt(value: string | null | undefined): number | null {
	if (!value) return null;
	const parsed = Number(value);
	return Number.isInteger(parsed) && parsed > 0 ? parsed : null;
}

function normalizeGenreNames(raw: unknown): string[] {
	let parsed = raw;
	if (typeof raw === "string") {
		try {
			parsed = JSON.parse(raw);
		} catch {
			return raw.trim() ? [raw.trim()] : [];
		}
	}
	if (!Array.isArray(parsed)) return [];
	const names: string[] = [];
	for (const entry of parsed) {
		if (typeof entry === "string" && entry.trim()) {
			names.push(entry.trim());
		} else if (
			entry &&
			typeof entry === "object" &&
			"name" in entry &&
			typeof entry.name === "string" &&
			entry.name.trim()
		) {
			names.push(entry.name.trim());
		}
	}
	return names;
}

/**
 * Reconstruct a `MediaDetails` payload from Riven's stored database item so the
 * details page still opens (allowing inspection, blacklisting, or deletion)
 * when upstream TMDB/TVDB metadata has been removed or is unreachable.
 */
export function buildFallbackMediaDetails(
	item: RivenFallbackItem,
	mediaType: "movie" | "tv",
	routeId: number,
): MediaDetails {
	const tmdbInt = toPositiveInt(item.tmdbId);
	const tvdbInt = toPositiveInt(item.tvdbId);
	const externalIds: ExternalId[] = [];
	if (item.imdbId) externalIds.push({ source: "imdb", id: item.imdbId });
	if (item.tmdbId) externalIds.push({ source: "tmdb", id: item.tmdbId });

	const genres: Genre[] = normalizeGenreNames(item.genres).map(
		(name, index) => ({
			id: index + 1,
			name,
			slug: name.toLowerCase().replace(/[^a-z0-9]+/g, "-"),
		}),
	);

	const seasons: SeasonSummary[] = [];
	const episodes: EpisodeSummary[] = [];

	if (mediaType === "tv" && Array.isArray(item.seasons)) {
		for (const season of item.seasons) {
			const seasonNumber = season.seasonNumber ?? 0;
			const seasonEpisodes = season.episodes ?? [];
			seasons.push({
				id: season.id,
				number: seasonNumber,
				name: season.title || `Season ${seasonNumber}`,
				episodeCount: seasonEpisodes.length,
				image: null,
				overview: null,
				airDate: null,
			});
			for (const ep of seasonEpisodes) {
				episodes.push({
					id: ep.id,
					name: ep.title || `Episode ${ep.episodeNumber ?? 0}`,
					overview: null,
					aired: ep.airedAt ?? null,
					runtime: ep.runtime ?? null,
					image: null,
					number: ep.episodeNumber ?? 0,
					absoluteNumber: ep.absoluteNumber ?? null,
					seasonNumber,
				});
			}
		}
	}

	return {
		id:
			mediaType === "movie"
				? (tmdbInt ?? routeId)
				: (tvdbInt ?? tmdbInt ?? routeId),
		type: mediaType,
		title:
			item.title ||
			item.fullTitle ||
			(mediaType === "movie" ? "Unavailable Movie" : "Unavailable Show"),
		overview: null,
		status: item.showStatus ?? null,
		year: item.year ?? null,
		releaseDate: item.airedAt ?? null,
		runtime: item.runtime ?? null,
		formattedRuntime: formatMinutesRuntime(item.runtime),
		homepage: null,
		certification: item.contentRating ?? "",
		posterPath: item.posterPath ?? null,
		backdropPath: null,
		logo: null,
		originalLanguage: item.language ?? null,
		originCountry: item.country ? [item.country] : [],
		budget: null,
		revenue: null,
		imdbId: item.imdbId ?? null,
		tmdbId: tmdbInt,
		voteAverage: null,
		externalIds,
		genres,
		cast: [],
		crew: [],
		spokenLanguages: [],
		productionCompanies: [],
		trailer: null,
		collection: null,
		seasons,
		episodes,
		episodeCount: episodes.length,
		recommendations: [],
		similar: [],
		traktRecommendations: [],
	};
}
