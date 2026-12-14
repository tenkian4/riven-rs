import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	formatLibraryReleaseDate,
	formatLibraryRowSubtitle,
	formatLibraryTypeLabel,
} from "./library-list.ts";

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
