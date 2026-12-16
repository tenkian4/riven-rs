import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	buildNotificationDetailsTarget,
	type FilterableNotification,
	filterNotifications,
} from "./notification-filter.ts";

const sample: FilterableNotification[] = [
	{
		title: "Dune: Part Two",
		message: "Download complete (2024)",
		type: "movie",
		severity: "success",
		read: false,
	},
	{
		title: "Black Doves · Season 2",
		message: "6 episodes ready",
		type: "season",
		severity: "success",
		read: true,
	},
	{
		title: "Severance · S02E04",
		message: "No new streams found",
		type: "episode",
		severity: "warning",
		read: false,
	},
	{
		title: "The Pitt",
		message: "Download failed",
		type: "show",
		severity: "error",
		read: false,
	},
];

describe("filterNotifications", () => {
	it("returns all items for 'all' with empty query", () => {
		assert.equal(filterNotifications(sample, "all", "").length, 4);
	});

	it("filters unread items", () => {
		const unread = filterNotifications(sample, "unread", "");
		assert.equal(unread.length, 3);
		assert.ok(unread.every((n) => !n.read));
	});

	it("filters movies vs shows (including seasons and episodes)", () => {
		assert.equal(filterNotifications(sample, "movies", "").length, 1);
		assert.equal(filterNotifications(sample, "shows", "").length, 3);
	});

	it("filters alerts (warnings and errors only)", () => {
		const alerts = filterNotifications(sample, "alerts", "");
		assert.equal(alerts.length, 2);
		assert.ok(alerts.every((n) => n.severity !== "success"));
	});

	it("combines tab filtering with case-insensitive search", () => {
		const res = filterNotifications(sample, "shows", "severance");
		assert.equal(res.length, 1);
		assert.equal(res[0].title, "Severance · S02E04");
	});
});

describe("buildNotificationDetailsTarget", () => {
	it("routes movies via TMDB id with no extra query params", () => {
		assert.deepEqual(
			buildNotificationDetailsTarget({
				type: "movie",
				tmdbId: "693134",
			}),
			{ id: "693134", mediaType: "movie", query: "" },
		);
	});

	it("routes episodes with TVDB fallback and season/episode params", () => {
		assert.deepEqual(
			buildNotificationDetailsTarget({
				type: "episode",
				tvdbId: "371980",
				seasonNumber: 2,
				episodeNumber: 4,
			}),
			{
				id: "371980",
				mediaType: "tv",
				query: "indexer=tvdb&season=2&episode=4",
			},
		);
	});

	it("returns null when neither TMDB nor TVDB id is present", () => {
		assert.equal(buildNotificationDetailsTarget({ type: "movie" }), null);
	});
});
