import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	formatLibraryAddedDate,
	formatLibraryReleaseDate,
	formatLibraryRowSubtitle,
	formatLibrarySourceProviders,
	formatLibraryTypeLabel,
	toggleLibraryColumnSort,
} from "./library-list.ts";

describe("formatLibrarySourceProviders", () => {
	it("formats and deduplicates known downloader providers", () => {
		assert.deepEqual(formatLibrarySourceProviders(null), []);
		assert.deepEqual(formatLibrarySourceProviders("usenet"), ["Usenet"]);
		assert.deepEqual(formatLibrarySourceProviders("alldebrid, usenet"), [
			"AllDebrid",
			"Usenet",
		]);
		assert.deepEqual(formatLibrarySourceProviders("realdebrid, real-debrid"), [
			"Real-Debrid",
		]);
	});
});

describe("formatLibraryTypeLabel", () => {
	it("formats known item types into capitalized labels", () => {
		assert.equal(formatLibraryTypeLabel("movie"), "Movie");
		assert.equal(formatLibraryTypeLabel("SHOW"), "Show");
		assert.equal(formatLibraryTypeLabel("season"), "Season");
		assert.equal(formatLibraryTypeLabel("episode"), "Episode");
	});
});

describe("formatLibraryRowSubtitle", () => {
	it("formats movie subtitles with indexer id and year", () => {
		assert.equal(
			formatLibraryRowSubtitle({
				rawType: "movie",
				indexer: "tmdb",
				externalId: "693134",
				year: "2024",
			}),
			"TMDB 693134 · 2024",
		);
	});

	it("prefers network over year for shows", () => {
		assert.equal(
			formatLibraryRowSubtitle({
				rawType: "show",
				indexer: "tvdb",
				externalId: "371980",
				network: "Apple TV+",
				year: "2022",
			}),
			"TVDB 371980 · Apple TV+",
		);
	});

	it("includes show title and SxxExx prefix for episode rows", () => {
		assert.equal(
			formatLibraryRowSubtitle({
				rawType: "episode",
				indexer: "tvdb",
				externalId: "371980",
				showTitle: "Severance",
				seasonNumber: 2,
				episodeNumber: 4,
			}),
			"Severance · S02E04 · TVDB 371980",
		);
	});
});

describe("formatLibraryReleaseDate", () => {
	it("prefers airedAt, falls back to year, then em-dash", () => {
		assert.equal(formatLibraryReleaseDate("2024-02-27", "2024"), "2024-02-27");
		assert.equal(formatLibraryReleaseDate(null, "2024"), "2024");
		assert.equal(formatLibraryReleaseDate(null, "N/A"), "—");
	});
});

describe("formatLibraryAddedDate", () => {
	it("formats ISO timestamps to YYYY-MM-DD and handles empty values", () => {
		assert.equal(
			formatLibraryAddedDate("2026-08-10T08:52:49.495642Z"),
			"2026-08-10",
		);
		assert.equal(formatLibraryAddedDate(null), "—");
		assert.equal(formatLibraryAddedDate("not-a-date"), "—");
	});
});

describe("toggleLibraryColumnSort", () => {
	it("toggles active column direction and uses defaultOrder when switching columns", () => {
		assert.equal(
			toggleLibraryColumnSort("date_desc", "size_asc", "size_desc", "desc"),
			"size_desc",
		);
		assert.equal(
			toggleLibraryColumnSort("size_desc", "size_asc", "size_desc", "desc"),
			"size_asc",
		);
		assert.equal(
			toggleLibraryColumnSort("size_asc", "size_asc", "size_desc", "desc"),
			"size_desc",
		);
		assert.equal(
			toggleLibraryColumnSort("date_desc", "title_asc", "title_desc", "asc"),
			"title_asc",
		);
	});
});
