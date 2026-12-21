import assert from "node:assert/strict";
import test from "node:test";
import {
	buildCalendarIcs,
	buildMonthGridCells,
	buildWeekGridCells,
	filterCalendarEvents,
	normalizeCalendarEvents,
	summarizeMonthEvents,
} from "./calendar-view.ts";

test("normalizeCalendarEvents emits both theatrical and streaming events for movies and resolves statuses", () => {
	const events = normalizeCalendarEvents(
		[
			{
				itemId: 37091,
				showTitle: "Digger",
				itemType: "movie",
				airedAt: "2026-09-28",
				streamingAt: "2026-12-29",
				tmdbId: "1248832",
				lastState: "Scraped",
			},
			{
				itemId: 101,
				showTitle: "Fallout",
				episodeTitle: "The Innovator",
				itemType: "episode",
				airedAt: "2026-12-16",
				airedAtUtc: "2026-12-16T20:00:00Z",
				season: 2,
				episode: 1,
				tvdbId: "422284",
				network: "Amazon",
				lastState: "Completed",
			},
			{
				itemId: 102,
				showTitle: "The Pitt",
				episodeTitle: "Delayed",
				itemType: "episode",
				airedAt: "2026-12-14",
				season: 2,
				episode: 3,
				tvdbId: "999",
				lastState: "Scraped",
			},
		],
		"2026-12-16",
	);

	assert.equal(events.length, 4);
	assert.deepEqual(
		events.map((e) => [e.dateKey, e.releaseKind, e.status, e.compactLabel]),
		[
			["2026-09-28", "movie", "missed", "Digger"],
			["2026-12-14", "episode", "missed", "The Pitt S02E03"],
			["2026-12-16", "episode", "ready", "Fallout S02E01"],
			["2026-12-29", "streaming", "upcoming", "Digger · Streaming"],
		],
	);
	assert.equal(events[2].episodeTitle, "The Innovator");
	assert.match(events[3].subtitle, /Theatrical 2026-09-28/);
});

test("filterCalendarEvents filters by releaseKind, status, and search query", () => {
	const events = normalizeCalendarEvents(
		[
			{
				itemId: 1,
				showTitle: "Digger",
				itemType: "movie",
				airedAt: "2026-12-11",
				streamingAt: "2026-12-29",
				lastState: "Indexed",
			},
			{
				itemId: 2,
				showTitle: "Fallout",
				episodeTitle: "The Innovator",
				itemType: "episode",
				airedAt: "2026-12-16",
				season: 2,
				episode: 1,
				network: "Amazon",
				lastState: "Completed",
			},
		],
		"2026-12-16",
	);

	const allEnabled = {
		movie: true,
		streaming: true,
		episode: true,
		show: true,
		season: true,
	};

	assert.equal(
		filterCalendarEvents(events, {
			enabledKinds: allEnabled,
			status: "missed",
			query: "",
		}).length,
		1,
	);
	assert.equal(
		filterCalendarEvents(events, {
			enabledKinds: { ...allEnabled, movie: false },
			status: "all",
			query: "digger",
		}).length,
		1,
	);
	assert.equal(
		filterCalendarEvents(events, {
			enabledKinds: allEnabled,
			status: "ready",
			query: "amazon",
		}).length,
		1,
	);
});

test("summarizeMonthEvents and grid builders compute accurate month & week ranges", () => {
	const events = normalizeCalendarEvents(
		[
			{
				itemId: 1,
				showTitle: "Past",
				itemType: "episode",
				airedAt: "2026-12-10",
				season: 1,
				episode: 1,
				lastState: "Completed",
			},
			{
				itemId: 2,
				showTitle: "Missed Ep",
				itemType: "episode",
				airedAt: "2026-12-12",
				season: 1,
				episode: 2,
				lastState: "Scraped",
			},
			{
				itemId: 3,
				showTitle: "Future Streaming",
				itemType: "movie",
				streamingAt: "2026-12-29",
				lastState: "Scraped",
			},
			{
				itemId: 4,
				showTitle: "Next Year Show",
				itemType: "show",
				airedAt: "2027-01-06",
				lastState: "Unreleased",
			},
		],
		"2026-12-16",
	);

	assert.deepEqual(summarizeMonthEvents(events, 2026, 12), {
		upcoming: 1,
		ready: 1,
		missed: 1,
		total: 3,
	});

	const monthCells = buildMonthGridCells(2026, 12, "2026-12-16");
	assert.equal(monthCells.length, 35);
	assert.equal(monthCells[0].dateKey, "2026-11-29");
	assert.equal(monthCells[monthCells.length - 1].dateKey, "2027-01-02");
	assert.equal(monthCells.find((c) => c.isToday)?.dateKey, "2026-12-16");

	const weekCells = buildWeekGridCells(2026, 12, 16, "2026-12-16");
	assert.equal(weekCells.length, 7);
	assert.equal(weekCells[0].dateKey, "2026-12-13");
	assert.equal(weekCells[6].dateKey, "2026-12-19");

	const ics = buildCalendarIcs(events);
	assert.match(ics, /BEGIN:VCALENDAR/);
	assert.match(ics, /SUMMARY:Future Streaming \(Streaming\)/);
	assert.match(ics, /DTSTART;VALUE=DATE:20261229/);
});

test("normalizeCalendarEvents deduplicates identical rows from overlapping upcoming/history windows", () => {
	const duplicateMovie = {
		itemId: 1947938,
		showTitle: "Focker In-Law",
		itemType: "movie",
		airedAt: "2026-11-21",
		streamingAt: "2026-12-29",
		tmdbId: "1400336",
		lastState: "Scraped",
	};
	const events = normalizeCalendarEvents(
		[duplicateMovie, { ...duplicateMovie }],
		"2026-12-21",
	);

	assert.equal(events.length, 2);
	assert.deepEqual(
		events.map((e) => e.id),
		["1947938:movie:2026-11-21", "1947938:streaming:2026-12-29"],
	);
});
