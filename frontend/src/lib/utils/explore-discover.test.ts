import assert from "node:assert/strict";
import test from "node:test";
import {
	applyPresetToState,
	buildDiscoverFilterParams,
	DEFAULT_EXPLORE_STATE,
	ExploreSnapshotMemoryCache,
	filterExploreItems,
	getActiveExploreChips,
	getGenreOptions,
} from "./explore-discover.ts";

test("buildDiscoverFilterParams produces TMDB discover params for filters and presets", () => {
	const params = buildDiscoverFilterParams(
		{
			preset: "custom",
			genres: [878, 53],
			yearWindow: "2020s",
			ratingFloor: "7.5",
			language: "en",
			sortBy: "vote_average.desc",
			studioId: 41077,
			hideInLibrary: true,
		},
		"2026-12-16",
	);

	assert.equal(params.with_genres, "878,53");
	assert.equal(params["primary_release_date.gte"], "2020-01-01");
	assert.equal(params["first_air_date.gte"], "2020-01-01");
	assert.equal(params["primary_release_date.lte"], "2029-12-31");
	assert.equal(params["vote_average.gte"], 7.5);
	assert.equal(params.with_original_language, "en");
	assert.equal(params.with_companies, "41077");
	assert.equal(params.sort_by, "vote_average.desc");
	assert.equal(params["vote_count.gte"], 100);

	const quick = buildDiscoverFilterParams(
		applyPresetToState(DEFAULT_EXPLORE_STATE, "quick_watch"),
		"2026-12-16",
	);
	assert.equal(quick["with_runtime.lte"], 105);
	assert.equal(quick["vote_average.gte"], 6.5);
});

test("filterExploreItems respects hideInLibrary and client-side search narrowing", () => {
	const items = [
		{
			id: 1,
			title: "Dune: Part Two",
			year: "2024",
			mediaType: "movie",
			voteAverage: 8.3,
			genres: ["Science Fiction", "Adventure"],
			genreIds: [878, 12],
			indexer: "tmdb",
		},
		{
			id: 2,
			title: "Already Owned Film",
			year: "2024",
			mediaType: "movie",
			voteAverage: 8.5,
			genres: ["Science Fiction"],
			genreIds: [878],
			indexer: "tmdb",
		},
		{
			id: 3,
			title: "Low Rated Old Movie",
			year: "1998",
			mediaType: "movie",
			voteAverage: 5.2,
			genres: ["Comedy"],
			genreIds: [35],
			indexer: "tmdb",
		},
	];

	const filtered = filterExploreItems(
		items,
		{
			...DEFAULT_EXPLORE_STATE,
			genres: [878],
			yearWindow: "2020s",
			ratingFloor: "7.5",
			hideInLibrary: true,
		},
		{
			enforceDiscoverFilters: true,
			todayIso: "2026-12-16",
			isInLibrary: (item) => item.id === 2,
		},
	);

	assert.deepEqual(
		filtered.map((i) => i.id),
		[1],
	);
});

test("getGenreOptions and getActiveExploreChips reflect scope and removable tags", () => {
	assert.ok(getGenreOptions("movie").some((g) => g.name === "Science Fiction"));
	assert.ok(getGenreOptions("tv").some((g) => g.name === "Sci-Fi & Fantasy"));
	assert.ok(
		getGenreOptions("both").some((g) => g.name === "Sci-Fi & Fantasy") &&
			getGenreOptions("both").some((g) => g.name === "Science Fiction"),
	);

	const chips = getActiveExploreChips({
		...DEFAULT_EXPLORE_STATE,
		preset: "hidden_gems",
		genres: [878],
		yearWindow: "2020s",
		ratingFloor: "8",
		language: "ja",
		studioId: 10342,
		hideInLibrary: true,
	});
	assert.deepEqual(
		chips.map((c) => c.kind),
		["preset", "genre", "year", "rating", "language", "studio", "hideInLibrary"],
	);
	assert.equal(chips.find((c) => c.kind === "studio")?.label, "Studio: Studio Ghibli");
});

test("ExploreSnapshotMemoryCache isolates stored results and bounds cache size", () => {
	const cache = new ExploreSnapshotMemoryCache<{ id: number }>(2);
	const makeEntry = (id: number) => ({
		discover: { ...DEFAULT_EXPLORE_STATE, genres: [878] },
		searchInput: `query-${id}`,
		mediaType: "movie" as const,
		rawSearchString: `query-${id}`,
		searchQuery: `query-${id}`,
		parsedSearch: null,
		filterParams: { with_genres: "878" },
		warnings: [],
		allowEmptySearch: true,
		scrollY: id * 100,
		kinds: {
			movie: { results: [{ id }], page: 2, total: 100, hasMore: true },
			tv: { results: [], page: 1, total: 0, hasMore: true },
			person: { results: [], page: 1, total: 0, hasMore: true },
			company: { results: [], page: 1, total: 0, hasMore: true },
		},
	});

	const k1 = cache.nextKey();
	const k2 = cache.nextKey();
	const k3 = cache.nextKey();
	const first = makeEntry(1);
	cache.set(k1, first);
	// Mutating caller objects after caching must not affect saved state
	first.discover.genres.push(35);
	first.kinds.movie.results.push({ id: 999 });

	const restored = cache.get(k1);
	assert.ok(restored);
	assert.deepEqual(restored.discover.genres, [878]);
	assert.deepEqual(restored.kinds.movie.results, [{ id: 1 }]);
	assert.equal(restored.kinds.movie.page, 2);

	cache.set(k2, makeEntry(2));
	cache.set(k3, makeEntry(3));
	// Bound of 2 evicts oldest key (k1) while retaining k2 and k3
	assert.equal(cache.get(k1), undefined);
	assert.equal(cache.get(k2)?.scrollY, 200);
	assert.equal(cache.get(k3)?.scrollY, 300);
});
