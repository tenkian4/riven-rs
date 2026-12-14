import assert from "node:assert/strict";
import test from "node:test";
import { healthKindLabel, healthStatusBadge, itemMayHaveFiles } from "./item-health.ts";

test("itemMayHaveFiles recognizes downloadable states and explicit file counts", () => {
	assert.equal(itemMayHaveFiles("Completed"), true);
	assert.equal(itemMayHaveFiles("PartiallyCompleted"), true);
	assert.equal(itemMayHaveFiles("partially_completed"), true);
	assert.equal(itemMayHaveFiles("Ongoing"), true);
	assert.equal(itemMayHaveFiles("Paused"), true);

	assert.equal(itemMayHaveFiles("Indexed"), false);
	assert.equal(itemMayHaveFiles("Unreleased"), false);
	assert.equal(itemMayHaveFiles("Failed"), false);
	assert.equal(itemMayHaveFiles("Indexed", 1), true);
	assert.equal(itemMayHaveFiles(null, 0), false);
});

test("healthStatusBadge maps all statuses to readable labels", () => {
	assert.equal(healthStatusBadge("HEALTHY").label, "Healthy");
	assert.equal(healthStatusBadge("REFRESHED").label, "Link refreshed");
	assert.equal(healthStatusBadge("UNHEALTHY").label, "Broken");
	assert.equal(healthStatusBadge("UNKNOWN").label, "Unverified");
});

test("healthKindLabel formats provider kinds", () => {
	assert.equal(healthKindLabel("USENET"), "Usenet");
	assert.equal(healthKindLabel("DEBRID"), "Debrid");
	assert.equal(healthKindLabel("UNKNOWN"), "Unknown");
});
