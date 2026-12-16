import type { TmdbListItem } from "#lib/gql/schema.js";
import type { ParsedSearchQuery } from "#lib/search-parser.js";
import type { FilterParams } from "#lib/services/search-store.svelte.js";
import {
	LANGUAGE_OPTIONS,
	MOVIE_GENRES,
	TV_GENRES,
} from "./tmdb-filters.ts";

export type ExploreYearWindow =
	| "all"
	| "upcoming"
	| "2026"
	| "2025"
	| "2020s"
	| "2010s"
	| "2000s"
	| "classic";

export type ExploreRatingFloor = "0" | "6" | "7" | "7.5" | "8";

export type ExplorePresetId =
	| "custom"
	| "hidden_gems"
	| "upcoming"
	| "quick_watch"
	| "acclaimed"
	| "classics_2000s"
	| "classics_90s";

export interface ExploreStudioOption {
	id: number;
	name: string;
	tagline: string;
}

export interface ExploreDiscoverState {
	preset: ExplorePresetId;
	genres: number[];
	yearWindow: ExploreYearWindow;
	ratingFloor: ExploreRatingFloor;
	language: string;
	sortBy: string;
	studioId: number | null;
	hideInLibrary: boolean;
}

export interface ExploreActiveChip {
	kind: "genre" | "year" | "rating" | "language" | "studio" | "preset" | "hideInLibrary";
	value: string;
	label: string;
}

export const DEFAULT_EXPLORE_STATE: ExploreDiscoverState = {
	preset: "custom",
	genres: [],
	yearWindow: "all",
	ratingFloor: "0",
	language: "",
	sortBy: "popularity.desc",
	studioId: null,
	hideInLibrary: false,
};

export const YEAR_WINDOW_OPTIONS: ReadonlyArray<{
	value: ExploreYearWindow;
	label: string;
}> = [
	{ value: "all", label: "Any Year" },
	{ value: "upcoming", label: "Upcoming" },
	{ value: "2026", label: "2026" },
	{ value: "2025", label: "2025" },
	{ value: "2020s", label: "2020s" },
	{ value: "2010s", label: "2010s" },
	{ value: "2000s", label: "2000s" },
	{ value: "classic", label: "Before 2000" },
];

export const RATING_FLOOR_OPTIONS: ReadonlyArray<{
	value: ExploreRatingFloor;
	label: string;
}> = [
	{ value: "0", label: "Any Rating" },
	{ value: "6", label: "6.0+" },
	{ value: "7", label: "7.0+" },
	{ value: "7.5", label: "7.5+" },
	{ value: "8", label: "8.0+" },
];

export const EXPLORE_SORT_OPTIONS: ReadonlyArray<{
	value: string;
	label: string;
}> = [
	{ value: "popularity.desc", label: "Most Popular" },
	{ value: "vote_average.desc", label: "Highest Rated" },
	{ value: "primary_release_date.desc", label: "Newest Releases" },
	{ value: "vote_count.desc", label: "Most Voted" },
];

export const EXPLORE_PRESETS: ReadonlyArray<{
	id: ExplorePresetId;
	label: string;
}> = [
	{ id: "custom", label: "Discover" },
	{ id: "hidden_gems", label: "Hidden Gems (8+)" },
	{ id: "upcoming", label: "Upcoming Releases" },
	{ id: "quick_watch", label: "Quick Watch (<105m)" },
	{ id: "acclaimed", label: "Critically Acclaimed" },
	{ id: "classics_2000s", label: "2000s Classics" },
	{ id: "classics_90s", label: "90s Throwbacks" },
];

export const POPULAR_EXPLORE_STUDIOS: ReadonlyArray<ExploreStudioOption> = [
	{ id: 41077, name: "A24", tagline: "Independent cinema & prestige drama" },
	{ id: 10342, name: "Studio Ghibli", tagline: "Iconic Japanese animated features" },
	{ id: 3, name: "Pixar", tagline: "Animated storytelling & family films" },
	{ id: 420, name: "Marvel Studios", tagline: "Superhero films & series" },
	{ id: 3268, name: "HBO", tagline: "Flagship drama & limited series" },
	{ id: 194232, name: "Apple Studios", tagline: "Originals & sci-fi tentpoles" },
	{ id: 174, name: "Warner Bros. Pictures", tagline: "Major theatrical releases" },
	{ id: 33, name: "Universal Pictures", tagline: "Blockbusters & thrillers" },
	{ id: 3172, name: "Blumhouse Productions", tagline: "Horror & high-concept suspense" },
	{ id: 2, name: "Walt Disney Pictures", tagline: "Family classics & adventures" },
	{ id: 5, name: "Columbia Pictures", tagline: "Studio features & franchises" },
	{ id: 178464, name: "Netflix", tagline: "Streaming originals worldwide" },
];

export function getGenreOptions(
	mediaType: "both" | "movie" | "tv" | "person" | "company",
): ReadonlyArray<{ id: number; name: string }> {
	if (mediaType === "movie") return MOVIE_GENRES;
	if (mediaType === "tv") return TV_GENRES;
	const seen = new Map<number, string>();
	for (const g of MOVIE_GENRES) seen.set(g.id, g.name);
	for (const g of TV_GENRES) if (!seen.has(g.id)) seen.set(g.id, g.name);
	return Array.from(seen.entries())
		.map(([id, name]) => ({ id, name }))
		.sort((a, b) => a.name.localeCompare(b.name));
}

function genreNameById(id: number): string {
	return (
		MOVIE_GENRES.find((g) => g.id === id)?.name ??
		TV_GENRES.find((g) => g.id === id)?.name ??
		`Genre ${id}`
	);
}

function setDateBounds(
	params: FilterParams,
	gte?: string,
	lte?: string,
): void {
	if (gte) {
		params["primary_release_date.gte"] = gte;
		params["first_air_date.gte"] = gte;
	}
	if (lte) {
		params["primary_release_date.lte"] = lte;
		params["first_air_date.lte"] = lte;
	}
}

export function buildDiscoverFilterParams(
	state: ExploreDiscoverState,
	todayIso: string,
): FilterParams {
	const params: FilterParams = {};

	if (state.genres.length > 0) {
		params.with_genres = state.genres.join(",");
	}

	switch (state.yearWindow) {
		case "upcoming":
			setDateBounds(params, todayIso, undefined);
			break;
		case "2026":
			setDateBounds(params, "2026-01-01", "2026-12-31");
			break;
		case "2025":
			setDateBounds(params, "2025-01-01", "2025-12-31");
			break;
		case "2020s":
			setDateBounds(params, "2020-01-01", "2029-12-31");
			break;
		case "2010s":
			setDateBounds(params, "2010-01-01", "2019-12-31");
			break;
		case "2000s":
			setDateBounds(params, "2000-01-01", "2009-12-31");
			break;
		case "classic":
			setDateBounds(params, undefined, "1999-12-31");
			break;
		default:
			break;
	}

	const floor = Number(state.ratingFloor);
	if (Number.isFinite(floor) && floor > 0) {
		params["vote_average.gte"] = floor;
	}

	if (state.language) {
		params.with_original_language = state.language;
	}

	if (state.studioId != null) {
		params.with_companies = String(state.studioId);
	}

	if (state.preset === "hidden_gems") {
		params["vote_average.gte"] = Math.max(floor, 8);
		params["vote_count.gte"] = 150;
		params["vote_count.lte"] = 2500;
	} else if (state.preset === "quick_watch") {
		params["with_runtime.lte"] = 105;
		params["vote_average.gte"] = Math.max(floor, 6.5);
	} else if (state.preset === "acclaimed") {
		params["vote_average.gte"] = Math.max(floor, 7.8);
		params["vote_count.gte"] = 500;
	} else if (state.preset === "classics_90s") {
		setDateBounds(params, "1990-01-01", "1999-12-31");
		params["vote_average.gte"] = Math.max(floor, 7.2);
		params["vote_count.gte"] = 250;
	} else if (state.preset === "classics_2000s" && state.yearWindow === "all") {
		setDateBounds(params, "2000-01-01", "2009-12-31");
		params["vote_average.gte"] = Math.max(floor, 7.5);
		params["vote_count.gte"] = 300;
	} else if (state.preset === "upcoming" && state.yearWindow === "all") {
		setDateBounds(params, todayIso, undefined);
	}

	if (state.sortBy !== "popularity.desc") {
		params.sort_by = state.sortBy;
		if (state.sortBy === "vote_average.desc" && !params["vote_count.gte"]) {
			params["vote_count.gte"] = 100;
		}
	}

	return params;
}

export function applyPresetToState(
	prev: ExploreDiscoverState,
	preset: ExplorePresetId,
): ExploreDiscoverState {
	if (preset === "custom") {
		return { ...DEFAULT_EXPLORE_STATE, hideInLibrary: prev.hideInLibrary };
	}

	const base: ExploreDiscoverState = {
		...DEFAULT_EXPLORE_STATE,
		hideInLibrary: prev.hideInLibrary,
		preset,
	};

	switch (preset) {
		case "hidden_gems":
			return { ...base, ratingFloor: "8", sortBy: "vote_average.desc" };
		case "upcoming":
			return { ...base, yearWindow: "upcoming", sortBy: "popularity.desc" };
		case "quick_watch":
			return { ...base, ratingFloor: "6", sortBy: "popularity.desc" };
		case "acclaimed":
			return { ...base, ratingFloor: "7.5", sortBy: "vote_average.desc" };
		case "classics_2000s":
			return { ...base, yearWindow: "2000s", ratingFloor: "7.5", sortBy: "vote_average.desc" };
		case "classics_90s":
			return { ...base, ratingFloor: "7", sortBy: "vote_average.desc" };
		default:
			return base;
	}
}

export function getActiveExploreChips(
	state: ExploreDiscoverState,
): ExploreActiveChip[] {
	const chips: ExploreActiveChip[] = [];

	if (state.preset !== "custom") {
		const presetLabel =
			EXPLORE_PRESETS.find((p) => p.id === state.preset)?.label ?? state.preset;
		chips.push({ kind: "preset", value: state.preset, label: presetLabel });
	}
	for (const gid of state.genres) {
		chips.push({
			kind: "genre",
			value: String(gid),
			label: genreNameById(gid),
		});
	}
	if (state.yearWindow !== "all") {
		const label =
			YEAR_WINDOW_OPTIONS.find((y) => y.value === state.yearWindow)?.label ??
			state.yearWindow;
		chips.push({ kind: "year", value: state.yearWindow, label });
	}
	if (state.ratingFloor !== "0") {
		chips.push({
			kind: "rating",
			value: state.ratingFloor,
			label: `★ ${state.ratingFloor}+`,
		});
	}
	if (state.language) {
		const label =
			LANGUAGE_OPTIONS.find((l) => l.value === state.language)?.label ??
			state.language.toUpperCase();
		chips.push({ kind: "language", value: state.language, label });
	}
	if (state.studioId != null) {
		const label =
			POPULAR_EXPLORE_STUDIOS.find((s) => s.id === state.studioId)?.name ??
			`Studio #${state.studioId}`;
		chips.push({
			kind: "studio",
			value: String(state.studioId),
			label: `Studio: ${label}`,
		});
	}
	if (state.hideInLibrary) {
		chips.push({
			kind: "hideInLibrary",
			value: "true",
			label: "Not in Library",
		});
	}

	return chips;
}

/**
 * Filter TMDB items client-side when keyword search is active alongside dropdown
 * filters (TMDB's `/search/*` endpoints ignore `/discover/*` parameters), and
 * always enforce `hideInLibrary`.
 */
export function filterExploreItems(
	items: TmdbListItem[],
	state: ExploreDiscoverState,
	options: {
		enforceDiscoverFilters: boolean;
		todayIso: string;
		isInLibrary: (item: TmdbListItem) => boolean;
	},
): TmdbListItem[] {
	const ratingFloor = Number(state.ratingFloor);

	return items.filter((item) => {
		if (state.hideInLibrary && options.isInLibrary(item)) {
			return false;
		}
		if (!options.enforceDiscoverFilters) {
			return true;
		}
		if (state.genres.length > 0) {
			const itemGenres = item.genres ?? [];
			const itemGenreIds = item.genreIds ?? [];
			const wantedNames = state.genres.map(genreNameById);
			const matchesAny =
				state.genres.some((gid) => itemGenreIds.includes(gid)) ||
				wantedNames.some((name) =>
					itemGenres.some((g) => g.toLowerCase() === name.toLowerCase()),
				);
			if (!matchesAny) return false;
		}
		if (Number.isFinite(ratingFloor) && ratingFloor > 0) {
			if ((item.voteAverage ?? 0) < ratingFloor) return false;
		}
		if (state.yearWindow !== "all") {
			const year = Number(item.year);
			if (!Number.isFinite(year) || year <= 0) return false;
			if (state.yearWindow === "upcoming") {
				const releaseDate = item.releaseDate ?? "";
				if (releaseDate && releaseDate < options.todayIso) return false;
				if (!releaseDate && year < Number(options.todayIso.slice(0, 4)))
					return false;
			} else if (state.yearWindow === "2026" && year !== 2026) return false;
			else if (state.yearWindow === "2025" && year !== 2025) return false;
			else if (state.yearWindow === "2020s" && (year < 2020 || year > 2029))
				return false;
			else if (state.yearWindow === "2010s" && (year < 2010 || year > 2019))
				return false;
			else if (state.yearWindow === "2000s" && (year < 2000 || year > 2009))
				return false;
			else if (state.yearWindow === "classic" && year >= 2000) return false;
		}
		return true;
	});
}

export type ExploreMediaType = "both" | "movie" | "tv" | "person" | "company";

export interface ExploreKindCacheState<T = TmdbListItem> {
	results: T[];
	page: number;
	total: number;
	hasMore: boolean;
}

export interface ExploreKindsCache<T = TmdbListItem> {
	movie: ExploreKindCacheState<T>;
	tv: ExploreKindCacheState<T>;
	person: ExploreKindCacheState<T>;
	company: ExploreKindCacheState<T>;
}

export interface ExploreStoreCachedSnapshot<T = TmdbListItem> {
	discover: ExploreDiscoverState;
	searchInput: string;
	mediaType: ExploreMediaType;
	rawSearchString: string;
	searchQuery: string;
	parsedSearch: ParsedSearchQuery | null;
	filterParams: FilterParams;
	warnings: string[];
	allowEmptySearch: boolean;
	scrollY: number;
	kinds: ExploreKindsCache<T>;
}

export interface ExploreHistorySnapshot {
	discover: ExploreDiscoverState;
	searchInput: string;
	mediaType: ExploreMediaType;
	rawSearchString: string;
	searchQuery: string;
	scrollY: number;
	cacheKey: string;
}

export function cloneExploreKinds<T = TmdbListItem>(
	kinds: ExploreKindsCache<T>,
): ExploreKindsCache<T> {
	return {
		movie: { ...kinds.movie, results: [...kinds.movie.results] },
		tv: { ...kinds.tv, results: [...kinds.tv.results] },
		person: { ...kinds.person, results: [...kinds.person.results] },
		company: { ...kinds.company, results: [...kinds.company.results] },
	};
}

function cloneCachedSnapshot<T = TmdbListItem>(
	entry: ExploreStoreCachedSnapshot<T>,
): ExploreStoreCachedSnapshot<T> {
	return {
		discover: {
			...entry.discover,
			genres: [...entry.discover.genres],
		},
		searchInput: entry.searchInput,
		mediaType: entry.mediaType,
		rawSearchString: entry.rawSearchString,
		searchQuery: entry.searchQuery,
		parsedSearch: entry.parsedSearch
			? {
					...entry.parsedSearch,
					tmdbParams: { ...entry.parsedSearch.tmdbParams },
					tvdbParams: { ...entry.parsedSearch.tvdbParams },
					warnings: [...entry.parsedSearch.warnings],
				}
			: null,
		filterParams: { ...entry.filterParams },
		warnings: [...entry.warnings],
		allowEmptySearch: entry.allowEmptySearch,
		scrollY: entry.scrollY,
		kinds: cloneExploreKinds(entry.kinds),
	};
}

/**
 * Bounded in-memory cache of Explore results and filter states keyed by
 * snapshot capture ID so Back navigation restores scrolled pages cleanly.
 */
export class ExploreSnapshotMemoryCache<T = TmdbListItem> {
	#entries = new Map<string, ExploreStoreCachedSnapshot<T>>();
	#maxEntries: number;
	#counter = 0;

	constructor(maxEntries = 8) {
		this.#maxEntries = Math.max(1, maxEntries);
	}

	nextKey(): string {
		this.#counter += 1;
		return `explore-${Date.now()}-${this.#counter}`;
	}

	set(key: string, entry: ExploreStoreCachedSnapshot<T>): void {
		if (this.#entries.has(key)) {
			this.#entries.delete(key);
		}
		this.#entries.set(key, cloneCachedSnapshot(entry));
		while (this.#entries.size > this.#maxEntries) {
			const oldestKey = this.#entries.keys().next().value;
			if (oldestKey === undefined) break;
			this.#entries.delete(oldestKey);
		}
	}

	get(key: string): ExploreStoreCachedSnapshot<T> | undefined {
		const entry = this.#entries.get(key);
		return entry ? cloneCachedSnapshot(entry) : undefined;
	}

	clear(): void {
		this.#entries.clear();
	}
}
