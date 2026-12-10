import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	DEFAULT_TEMPLATES,
	getTemplateVariables,
	insertTokenAtSelection,
	renderNotificationTemplate,
} from "./notification-template.ts";

describe("getTemplateVariables", () => {
	it("excludes show-only variables for MOVIE and includes them for EPISODE", () => {
		const movieKeys = getTemplateVariables("MOVIE").map((v) => v.key);
		const showKeys = getTemplateVariables("EPISODE").map((v) => v.key);

		assert.ok(!movieKeys.includes("season"));
		assert.ok(!movieKeys.includes("episode"));
		assert.ok(!movieKeys.includes("tvdb_link"));
		assert.ok(showKeys.includes("season"));
		assert.ok(showKeys.includes("episode"));
		assert.ok(showKeys.includes("episode_title"));
		assert.ok(showKeys.includes("tvdb_link"));
	});
});

describe("renderNotificationTemplate", () => {
	it("renders default movie and episode templates with sample data", () => {
		const movieTitle = renderNotificationTemplate(
			DEFAULT_TEMPLATES.MOVIE.title,
			"MOVIE",
		);
		assert.equal(movieTitle, "Downloaded: Blade Runner 2049 (2017)");

		const episodeBody = renderNotificationTemplate(
			DEFAULT_TEMPLATES.EPISODE.body,
			"EPISODE",
		);
		assert.equal(episodeBody, "Woe's Hollow S02E04 — WEB-DL 2160p");
	});
});

describe("insertTokenAtSelection", () => {
	it("inserts with a smart leading space when appended after text", () => {
		const res = insertTokenAtSelection("Downloaded:", "{{title}}", 11, 11);
		assert.equal(res.value, "Downloaded:{{title}}");

		const spaced = insertTokenAtSelection("Hello", "{{title}}", 5, 5);
		assert.equal(spaced.value, "Hello {{title}}");
		assert.equal(spaced.caret, "Hello {{title}}".length);
	});

	it("replaces a selected range cleanly", () => {
		const res = insertTokenAtSelection("Movie (YEAR)", "{{year}}", 7, 11);
		assert.equal(res.value, "Movie ({{year}})");
	});
});
