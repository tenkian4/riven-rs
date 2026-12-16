import assert from "node:assert/strict";
import test from "node:test";
import {
	buildItemTimeline,
	formatEpisodeTag,
	formatTimelineDuration,
	formatTimelineTimestamp,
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
					entryType: "MEDIA",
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
									entryType: "MEDIA",
									createdAt: "2026-01-01T10:05:00Z",
									provider: "Easynews",
								},
								{
									id: 11,
									entryType: "SUBTITLE",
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
	assert.equal(model.waitingRelease, null);
});

test("buildItemTimeline shows waiting for streaming release when movie streamingAt is in the future", () => {
	const nowMs = Date.parse("2026-12-16T09:00:00Z");
	const model = buildItemTimeline(
		{
			id: 37091,
			itemType: "MOVIE",
			state: "SCRAPED",
			createdAt: "2026-10-01T10:00:00Z",
			indexedAt: "2026-10-01T10:01:00Z",
			airedAt: "2026-09-28",
			streamingAt: "2026-12-29",
		},
		[],
		nowMs,
	);

	assert.equal(model.waitingRelease?.kind, "streaming");
	assert.equal(model.waitingRelease?.label, "Waiting for streaming release");
	assert.equal(model.waitingRelease?.date, "2026-12-29");
	assert.equal(model.waitingRelease?.dateOnly, true);
	assert.match(model.waitingRelease?.detail ?? "", /Dec 29/);
	assert.match(model.waitingRelease?.detail ?? "", /Sep 28/);
	assert.equal(model.entries[0]?.kind, "WAITING_RELEASE");
	assert.equal(model.entries[0]?.dateOnly, true);
});

test("buildItemTimeline shows waiting to air and next episode dates for unreleased and ongoing shows", () => {
	const nowMs = Date.parse("2026-12-16T09:00:00Z");

	const unreleasedShow = buildItemTimeline(
		{
			id: 1951932,
			itemType: "SHOW",
			state: "UNRELEASED",
			createdAt: "2026-12-15T12:00:00Z",
			indexedAt: "2026-12-15T12:01:00Z",
			airedAt: "2027-01-06",
			seasons: [
				{
					seasonNumber: 0,
					state: "UNRELEASED",
					airedAt: "2026-12-20",
					episodes: [{ episodeNumber: 1, state: "UNRELEASED", airedAt: "2026-12-20" }],
				},
				{
					seasonNumber: 1,
					state: "UNRELEASED",
					airedAt: "2027-01-06",
					episodes: [
						{ episodeNumber: 1, state: "UNRELEASED", airedAt: "2027-01-06" },
						{ episodeNumber: 2, state: "UNRELEASED", airedAt: "2027-01-13" },
					],
				},
			],
		},
		[],
		nowMs,
	);

	assert.equal(unreleasedShow.waitingRelease?.kind, "air");
	assert.equal(unreleasedShow.waitingRelease?.label, "Waiting to air");
	assert.equal(unreleasedShow.waitingRelease?.date, "2027-01-06");
	assert.equal(unreleasedShow.waitingRelease?.episodeTag, "S01E01");
	assert.match(unreleasedShow.milestones[2]?.detail ?? "", /After/);
	assert.equal(unreleasedShow.entries[0]?.kind, "WAITING_RELEASE");

	const ongoingShow = buildItemTimeline(
		{
			id: 88,
			itemType: "SHOW",
			state: "ONGOING",
			createdAt: "2026-11-01T10:00:00Z",
			indexedAt: "2026-11-01T10:01:00Z",
			seasons: [
				{
					seasonNumber: 1,
					state: "ONGOING",
					episodes: [
						{ episodeNumber: 4, state: "COMPLETED", airedAtUtc: "2026-12-09T01:00:00Z" },
						{ episodeNumber: 5, state: "UNRELEASED", airedAtUtc: "2026-12-23T01:00:00Z" },
					],
				},
			],
		},
		[],
		nowMs,
	);

	assert.equal(ongoingShow.waitingRelease?.kind, "next_episode");
	assert.equal(ongoingShow.waitingRelease?.label, "Waiting for next episode");
	assert.equal(ongoingShow.waitingRelease?.episodeTag, "S01E05");
	assert.equal(ongoingShow.waitingRelease?.dateOnly, false);
});

test("buildItemTimeline shows TBA wait banner when item is UNRELEASED with no dates and preserves calendar date on NaiveDate formatting", () => {
	const nowMs = Date.parse("2026-12-16T09:00:00Z");
	const tbaMovie = buildItemTimeline(
		{
			id: 99,
			itemType: "MOVIE",
			state: "UNRELEASED",
			createdAt: "2026-12-10T10:00:00Z",
			indexedAt: "2026-12-10T10:01:00Z",
		},
		[],
		nowMs,
	);

	assert.equal(tbaMovie.waitingRelease?.kind, "theatrical");
	assert.equal(tbaMovie.waitingRelease?.label, "Waiting to be released");
	assert.equal(tbaMovie.waitingRelease?.date, null);
	assert.equal(tbaMovie.milestones[2]?.detail, "Release date TBA");
	assert.equal(tbaMovie.entries.some((e) => e.kind === "WAITING_RELEASE"), false);

	const formatted = formatTimelineTimestamp("2027-01-06", { nowMs });
	assert.match(formatted, /Jan\s+6,\s+2027/);
});
