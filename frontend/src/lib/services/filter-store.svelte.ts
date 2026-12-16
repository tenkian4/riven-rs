import { createContext } from "svelte";
import {
	CONTENT_RATINGS,
	LANGUAGE_OPTIONS,
	MOVIE_GENRES,
	SORT_OPTIONS,
	TV_GENRES,
	type ContentRating,
} from "#lib/utils/tmdb-filters.js";
import type { FilterParams } from "./search-store.svelte";

export {
	CONTENT_RATINGS,
	LANGUAGE_OPTIONS,
	MOVIE_GENRES,
	SORT_OPTIONS,
	TV_GENRES,
	type ContentRating,
};

// Slider configuration defaults
export const RUNTIME_CONFIG = { min: 0, max: 400, step: 10 } as const;
export const VOTE_AVERAGE_CONFIG = { min: 0, max: 10, step: 0.5 } as const;
export const VOTE_COUNT_CONFIG = { min: 0, max: 1000, step: 50 } as const;

/**
 * Filter store using Svelte 5 runes
 */
export class FilterStore {
	// Date filters
	releaseDateFrom = $state("");
	releaseDateTo = $state("");

	// Genre filter
	withGenres = $state<number[]>([]);

	// Language filter
	withOriginalLanguage = $state("");

	// Content rating (movies only)
	certifications = $state<ContentRating[]>([]);

	// Runtime (minutes)
	runtimeMin = $state<number>(RUNTIME_CONFIG.min);
	runtimeMax = $state<number>(RUNTIME_CONFIG.max);

	// Vote average (0-10)
	voteAverageMin = $state<number>(VOTE_AVERAGE_CONFIG.min);
	voteAverageMax = $state<number>(VOTE_AVERAGE_CONFIG.max);

	// Vote count
	voteCountMin = $state<number>(VOTE_COUNT_CONFIG.min);
	voteCountMax = $state<number>(VOTE_COUNT_CONFIG.max);

	// Sort
	sortBy = $state("popularity.desc");

	// UI state
	isOpen = $state(false);

	get hasActiveFilters(): boolean {
		return (
			this.releaseDateFrom !== "" ||
			this.releaseDateTo !== "" ||
			this.withGenres.length > 0 ||
			this.withOriginalLanguage !== "" ||
			this.certifications.length > 0 ||
			this.runtimeMin !== RUNTIME_CONFIG.min ||
			this.runtimeMax !== RUNTIME_CONFIG.max ||
			this.voteAverageMin !== VOTE_AVERAGE_CONFIG.min ||
			this.voteAverageMax !== VOTE_AVERAGE_CONFIG.max ||
			this.voteCountMin !== VOTE_COUNT_CONFIG.min ||
			this.voteCountMax !== VOTE_COUNT_CONFIG.max ||
			this.sortBy !== "popularity.desc"
		);
	}

	get activeFilterCount(): number {
		let count = 0;
		if (this.releaseDateFrom || this.releaseDateTo) count++;
		if (this.withGenres.length > 0) count++;
		if (this.withOriginalLanguage) count++;
		if (this.certifications.length > 0) count++;
		if (
			this.runtimeMin !== RUNTIME_CONFIG.min ||
			this.runtimeMax !== RUNTIME_CONFIG.max
		)
			count++;
		if (
			this.voteAverageMin !== VOTE_AVERAGE_CONFIG.min ||
			this.voteAverageMax !== VOTE_AVERAGE_CONFIG.max
		)
			count++;
		if (
			this.voteCountMin !== VOTE_COUNT_CONFIG.min ||
			this.voteCountMax !== VOTE_COUNT_CONFIG.max
		)
			count++;
		if (this.sortBy !== "popularity.desc") count++;
		return count;
	}

	/**
	 * Build TMDB API parameters - includes both movie and TV date params
	 * so the server can use the appropriate ones per media type
	 */
	buildParams(mediaType?: "movie" | "tv"): FilterParams {
		const params: FilterParams = {};

		// Date filters - include both variants, server will use appropriate one
		if (this.releaseDateFrom) {
			params["primary_release_date.gte"] = this.releaseDateFrom;
			params["first_air_date.gte"] = this.releaseDateFrom;
		}
		if (this.releaseDateTo) {
			params["primary_release_date.lte"] = this.releaseDateTo;
			params["first_air_date.lte"] = this.releaseDateTo;
		}

		// Genres
		if (this.withGenres.length > 0) {
			params.with_genres = this.withGenres.join(",");
		}

		// Language
		if (this.withOriginalLanguage) {
			params.with_original_language = this.withOriginalLanguage;
		}

		// Certifications (movies only - TV will ignore)
		if (this.certifications.length > 0) {
			params.certification_country = "US";
			params.certification = this.certifications.join("|");
		}

		// Runtime
		if (this.runtimeMin > RUNTIME_CONFIG.min)
			params["with_runtime.gte"] = this.runtimeMin;
		if (this.runtimeMax < RUNTIME_CONFIG.max)
			params["with_runtime.lte"] = this.runtimeMax;

		// Vote average
		if (this.voteAverageMin > VOTE_AVERAGE_CONFIG.min)
			params["vote_average.gte"] = this.voteAverageMin;
		if (this.voteAverageMax < VOTE_AVERAGE_CONFIG.max)
			params["vote_average.lte"] = this.voteAverageMax;

		// Vote count
		if (this.voteCountMin > VOTE_COUNT_CONFIG.min)
			params["vote_count.gte"] = this.voteCountMin;
		if (this.voteCountMax < VOTE_COUNT_CONFIG.max)
			params["vote_count.lte"] = this.voteCountMax;

		// Sort
		if (this.sortBy !== "popularity.desc") {
			let sortValue = this.sortBy;
			if (mediaType === "tv" && sortValue.includes("primary_release_date")) {
				sortValue = sortValue.replace("primary_release_date", "first_air_date");
			}
			params.sort_by = sortValue;
		}

		return params;
	}

	toggleGenre(genreId: number): void {
		const idx = this.withGenres.indexOf(genreId);
		if (idx === -1) {
			this.withGenres = [...this.withGenres, genreId];
		} else {
			this.withGenres = this.withGenres.filter((id) => id !== genreId);
		}
	}

	toggleCertification(cert: ContentRating): void {
		const idx = this.certifications.indexOf(cert);
		if (idx === -1) {
			this.certifications = [...this.certifications, cert];
		} else {
			this.certifications = this.certifications.filter((c) => c !== cert);
		}
	}

	reset(): void {
		this.releaseDateFrom = "";
		this.releaseDateTo = "";
		this.withGenres = [];
		this.withOriginalLanguage = "";
		this.certifications = [];
		this.runtimeMin = RUNTIME_CONFIG.min;
		this.runtimeMax = RUNTIME_CONFIG.max;
		this.voteAverageMin = VOTE_AVERAGE_CONFIG.min;
		this.voteAverageMax = VOTE_AVERAGE_CONFIG.max;
		this.voteCountMin = VOTE_COUNT_CONFIG.min;
		this.voteCountMax = VOTE_COUNT_CONFIG.max;
		this.sortBy = "popularity.desc";
	}

	open(): void {
		this.isOpen = true;
	}

	close(): void {
		this.isOpen = false;
	}
}

export const [getFilterStore, setFilterStore] = createContext<FilterStore>();
