import assert from "node:assert/strict";
import test from "node:test";
import {
	buildItemTimeline,
	formatEpisodeTag,
	formatTimelineDuration,
} from "./item-timeline.ts";

test("formatTimelineDuration formats elapsed durations cleanly", () => {
	assert.equal(
		formatTimelineDuration("2026-12-12T14:00:00Z", "2026-12-12T14:00:00Z"),
		"< 1s",
	);
	assert.equal(
		formatTimelineDuration("2026-12-12T14:00:00Z", "2026-12-12T14:00:42Z"),
		"42s",
	);
	assert.equal(
		formatTimelineDuration("2026-12-12T14:02:06Z", "2026-12-12T14:05:18Z"),
		"3m 12s",
	);
	assert.equal(
		formatTimelineDuration("2026-12-12T10:00:00Z", "2026-12-12T12:15:00Z"),
		"2h 15m",
	);
	assert.equal(
		formatTimelineDuration("2026-12-10T10:00:00Z", "2026-12-14T13:00:00Z"),
		"4d 3h",
	);
	assert.equal(
		formatTimelineDuration("2026-12-12T14:05:00Z", "2026-12-12T14:00:00Z"),
		null,
	);
});

test("formatEpisodeTag pads season and episode numbers", () => {
	assert.equal(formatEpisodeTag(1, 2), "S01E02");
	assert.equal(formatEpisodeTag(12, null), "S12");
	assert.equal(formatEpisodeTag(null, 3), null);
});

test("buildItemTimeline merges permanent milestones with recent activity events without duplicating matching requests/scrapes/downloads", () => {
	const model = buildItemTimeline(
		{
			id: 42,
			createdAt: "2026-12-12T14:02:06Z",
			indexedAt: "2026-12-12T14:02:11Z",
			scrapedAt: "2026-12-12T14:04:40Z",
			scrapedTimes: 2,
			addedBy: "kris",
			filesystemEntries: [
				{
					id: 99,
					entryType: "media",
					createdAt: "2026-12-12T14:05:18Z",
					provider: "RealDebrid",
					originalFilename: "Movie.2026.2160p.mkv",
				},
			],
		},
		[
			{
				id: 1,
				at: "2026-12-12T14:02:08Z",
				kind: "REQUESTED",
				detail: null,
			},
			{
				id: 2,
				at: "2026-12-12T14:03:22Z",
				kind: "DOWNLOAD_FAILED",
				detail: "Torrent uncached",
			},
			{
				id: 3,
				at: "2026-12-12T14:04:40Z",
				kind: "SCRAPED",
				detail: "Found 14 releases",
			},
			{
				id: 4,
				at: "2026-12-12T14:05:18Z",
				kind: "DOWNLOADED",
				detail: "Downloaded via RealDebrid",
			},
		],
	);

	assert.equal(model.timeToFirstFile, "3m 12s");
	assert.equal(model.mediaFileCount, 1);
	assert.deepEqual(
		model.milestones.map((m) => [m.key, m.reached]),
		[
			["added", true],
			["indexed", true],
			["scraped", true],
			["downloaded", true],
		],
	);
	assert.equal(model.milestones[0].detail, "by kris");
	assert.equal(model.milestones[2].detail, "2 attempts");
	assert.equal(model.milestones[3].detail, "RealDebrid");

	// Should include DOWNLOADED, SCRAPED, DOWNLOAD_FAILED, synthetic INDEXED, REQUESTED (no duplicate ADDED/SCRAPED/DOWNLOADED)
	assert.deepEqual(
		model.entries.map((e) => e.kind),
		["DOWNLOADED", "SCRAPED", "DOWNLOAD_FAILED", "INDEXED", "REQUESTED"],
	);
});

test("buildItemTimeline falls back cleanly for older items with pruned activity events and TV show episode files", () => {
	const model = buildItemTimeline(
		{
			id: 77,
			createdAt: "2026-01-01T10:00:00Z",
			indexedAt: "2026-01-01T10:01:00Z",
			scrapedAt: "2026-01-01T10:02:00Z",
			scrapedTimes: 1,
			addedBy: "tenkian",
			seasons: [
				{
					seasonNumber: 2,
					scrapedAt: "2026-01-02T08:00:00Z",
					episodes: [
						{
							episodeNumber: 1,
							filesystemEntries: [
								{
									id: 10,
									entryType: "media",
									createdAt: "2026-01-01T10:05:00Z",
									provider: "Easynews",
								},
								{
									id: 11,
									entryType: "subtitle",
									createdAt: "2026-01-01T10:06:00Z",
								},
							],
						},
						{
							episodeNumber: 3,
							filesystemEntries: [
								{
									id: 12,
									entryType: "media",
									createdAt: "2026-01-02T08:02:00Z",
									provider: "RealDebrid",
								},
							],
						},
					],
				},
			],
		},
		[],
	);

	assert.equal(model.mediaFileCount, 2);
	assert.equal(model.timeToFirstFile, "5m");
	assert.equal(model.milestones[2].at, "2026-01-02T08:00:00Z");
	assert.equal(model.milestones[3].at, "2026-01-02T08:02:00Z");
	assert.equal(model.milestones[3].detail, "2 files");
	assert.deepEqual(
		model.entries.map((e) => [e.kind, e.episodeTag, e.synthetic]),
		[
			["DOWNLOADED", "S02E03", true],
			["SCRAPED", null, true],
			["INDEXED", null, true],
			["ADDED", null, true],
		],
	);
});
