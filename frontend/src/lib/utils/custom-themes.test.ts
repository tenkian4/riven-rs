import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	buildCustomThemeCss,
	contrastForeground,
	makeCustomThemeKey,
	sanitizeCustomTheme,
	sanitizeHex,
	type CustomTheme,
} from "./custom-themes.ts";

describe("custom-themes", () => {
	it("sanitizes hex colors and rejects injection payloads", () => {
		assert.equal(sanitizeHex("#FACC15", "#000000"), "#facc15");
		assert.equal(sanitizeHex("red; } body { display:none }", "#11131a"), "#11131a");
		assert.equal(sanitizeHex("#123", "#11131a"), "#11131a");
	});

	it("computes readable foreground contrast for light and dark primary colors", () => {
		assert.equal(contrastForeground("#facc15"), "#09090b");
		assert.equal(contrastForeground("#1e1b4b"), "#fafafa");
	});

	it("generates unique slugified keys for custom themes", () => {
		assert.equal(makeCustomThemeKey("Midnight Emerald!"), "custom-midnight-emerald");
		assert.equal(
			makeCustomThemeKey("Midnight Emerald", ["custom-midnight-emerald"]),
			"custom-midnight-emerald-2",
		);
	});

	it("generates valid scoped CSS and drops invalid theme keys", () => {
		const valid: CustomTheme = {
			key: "custom-ocean",
			name: "Ocean",
			bg: "#0b1220",
			card: "#131c31",
			fg: "#f1f5f9",
			primary: "#38bdf8",
			accent: "#818cf8",
			border: "#233252",
			radius: "0.5rem",
			font: "mono",
		};
		const css = buildCustomThemeCss([valid]);
		assert.ok(css.includes('html[data-theme="custom-ocean"]'));
		assert.ok(css.includes("--primary: #38bdf8;"));
		assert.ok(css.includes("--radius: 0.5rem;"));
		assert.ok(css.includes('--font-sans: "JetBrains Mono"'));

		assert.equal(
			sanitizeCustomTheme({ ...valid, key: 'custom-bad"]{body{}}' }),
			null,
		);
	});
});
