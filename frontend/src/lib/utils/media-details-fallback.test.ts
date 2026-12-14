import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	buildFallbackMediaDetails,
	formatMinutesRuntime,
	isUpstreamNotFoundError,
} from "./media-details-fallback.ts";

describe("isUpstreamNotFoundError", () => {
	it("detects TMDB 404 GraphQL errors", () => {
		const err = new Error(
			'TMDB request failed: http request failed with status 404 Not Found: {"success":false,"status_code":34,"status_message":"The resource you requested could not be found."}',
		);
		assert.equal(isUpstreamNotFoundError(err), true);
	});

	it("returns false for transient network or 500 errors", () => {
		assert.equal(
			isUpstreamNotFoundError(new Error("TMDB request failed: status 503")),
			false,
		);
		assert.equal(isUpstreamNotFoundError(null), false);
	});
});

describe("formatMinutesRuntime", () => {
	it("formats hours and minutes consistently", () => {
		assert.equal(formatMinutesRuntime(119), "1h 59m");
		assert.equal(formatMinutesRuntime(120), "2h");
		assert.equal(formatMinutesRuntime(45), "45m");
		assert.equal(formatMinutesRuntime(null), null);
		assert.equal(formatMinutesRuntime(0), null);
	});
});

describe("buildFallbackMediaDetails", () => {
	it("builds movie details from Riven stored metadata when TMDB returns 404", () => {
		const details = buildFallbackMediaDetails(
			{
				id: 37270,
				title: "No Way Home",
				state: "Scraped",
				imdbId: "tt43613569",
				tmdbId: "1719380",
				posterPath: "https://image.tmdb.org/t/p/w500/poster.jpg",
				airedAt: "2026-09-10",
				year: 2026,
				genres: ["Horror", "Adventure", "Action"],
				runtime: 119,
				language: "en",
			},
			"movie",
			1719380,
		);

		assert.equal(details.id, 1719380);
		assert.equal(details.type, "movie");
		assert.equal(details.title, "No Way Home");
		assert.equal(details.year, 2026);
		assert.equal(details.formattedRuntime, "1h 59m");
		assert.equal(details.originalLanguage, "en");
		assert.equal(details.imdbId, "tt43613569");
		assert.equal(details.tmdbId, 1719380);
		assert.deepEqual(
			details.genres.map((g) => g.name),
			["Horror", "Adventure", "Action"],
		);
		assert.deepEqual(details.externalIds, [
			{ source: "imdb", id: "tt43613569" },
			{ source: "tmdb", id: "1719380" },
		]);
		assert.deepEqual(details.seasons, []);
		assert.deepEqual(details.episodes, []);
	});

	it("preserves seasons and episodes for TV show fallbacks", () => {
		const details = buildFallbackMediaDetails(
			{
				id: 99,
				title: "Removed Show",
				tvdbId: "55555",
				tmdbId: "12345",
				year: 2024,
				showStatus: "Ended",
				seasons: [
					{
						id: 100,
						seasonNumber: 1,
						title: "Season 1",
						episodes: [
							{
								id: 101,
								episodeNumber: 1,
								title: "Pilot",
								runtime: 50,
								airedAt: "2024-01-01",
							},
						],
					},
				],
			},
			"tv",
			55555,
		);

		assert.equal(details.id, 55555);
		assert.equal(details.status, "Ended");
		assert.equal(details.episodeCount, 1);
		assert.equal(details.seasons[0].number, 1);
		assert.equal(details.episodes[0].name, "Pilot");
		assert.equal(details.episodes[0].seasonNumber, 1);
	});
});
