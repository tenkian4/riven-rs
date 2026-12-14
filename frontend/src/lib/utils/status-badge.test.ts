import assert from "node:assert/strict";
import test from "node:test";
import { statusDotClass } from "./status-badge.ts";

test("statusDotClass maps every known MediaItemState and falls back cleanly", () => {
	assert.match(statusDotClass("Completed"), /emerald/);
	assert.match(statusDotClass("PartiallyCompleted"), /teal/);
	assert.match(statusDotClass("Ongoing"), /bg-primary/);
	assert.match(statusDotClass("Scraped"), /sky/);
	assert.match(statusDotClass("Indexed"), /blue/);
	assert.equal(statusDotClass("Unreleased"), "bg-muted-foreground");
	assert.equal(statusDotClass("Paused"), "bg-muted-foreground");
	assert.match(statusDotClass("Failed"), /bg-destructive/);
	assert.match(statusDotClass("CustomUnknown"), /bg-primary/);
});
