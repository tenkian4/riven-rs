import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	formatMediaServerName,
	formatMediaServerPlayLabel,
	isSafeHttpUrl,
} from "./media-server-play.ts";

describe("formatMediaServerName", () => {
	it("formats known server names and falls back to title-case", () => {
		assert.equal(formatMediaServerName("plex"), "Plex");
		assert.equal(formatMediaServerName("jellyfin"), "Jellyfin");
		assert.equal(formatMediaServerName("emby"), "Emby");
		assert.equal(formatMediaServerName("custom"), "Custom");
	});
});

describe("formatMediaServerPlayLabel", () => {
	it("names the active service when a single provider is configured", () => {
		assert.equal(formatMediaServerPlayLabel(["plex"]), "Play on Plex");
		assert.equal(formatMediaServerPlayLabel(["jellyfin"]), "Play on Jellyfin");
		assert.equal(formatMediaServerPlayLabel(["emby"]), "Play on Emby");
	});

	it("uses a generic label when multiple providers are configured or none", () => {
		assert.equal(
			formatMediaServerPlayLabel(["plex", "jellyfin"]),
			"Play on Media Server",
		);
		assert.equal(formatMediaServerPlayLabel([]), "Play");
		assert.equal(formatMediaServerPlayLabel(null), "Play");
	});
});

describe("isSafeHttpUrl", () => {
	it("accepts http/https URLs and rejects javascript/data schemes", () => {
		assert.equal(isSafeHttpUrl("https://app.plex.tv/desktop/#!/server/abc"), true);
		assert.equal(isSafeHttpUrl("http://localhost:8096/web/index.html"), true);
		assert.equal(isSafeHttpUrl("javascript:alert(1)"), false);
		assert.equal(isSafeHttpUrl(null), false);
	});
});
