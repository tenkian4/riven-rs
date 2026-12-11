import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, it } from "node:test";

const frontendRoot = resolve(import.meta.dirname, "../../..");

describe("PWA manifest and HTML shell", () => {
	it("links manifest.webmanifest and defines a static title in app.html", () => {
		const html = readFileSync(resolve(frontendRoot, "src/app.html"), "utf8");
		assert.match(html, /<title>Riven<\/title>/);
		assert.match(html, /<link\s+rel="manifest"\s+href="\/manifest\.webmanifest"/);
	});

	it("provides distinct un-queried PNG files for any and maskable icons", () => {
		const raw = readFileSync(
			resolve(frontendRoot, "static/manifest.webmanifest"),
			"utf8",
		);
		const manifest = JSON.parse(raw) as {
			id: string;
			start_url: string;
			scope: string;
			display: string;
			icons: Array<{
				src: string;
				sizes: string;
				type: string;
				purpose?: string;
			}>;
		};

		assert.equal(manifest.id, "/");
		assert.equal(manifest.start_url, "/");
		assert.equal(manifest.scope, "/");
		assert.equal(manifest.display, "standalone");

		const seenSrc = new Set<string>();
		for (const icon of manifest.icons) {
			assert.ok(
				!icon.src.includes("?"),
				`manifest icon src should avoid query strings: ${icon.src}`,
			);
			assert.ok(
				!seenSrc.has(icon.src),
				`duplicate manifest icon src: ${icon.src}`,
			);
			seenSrc.add(icon.src);

			const filePath = resolve(frontendRoot, "static", icon.src.slice(1));
			assert.ok(existsSync(filePath), `missing static icon file: ${filePath}`);
			const header = readFileSync(filePath).subarray(0, 8);
			assert.deepEqual(
				[...header],
				[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a],
				`invalid PNG signature: ${icon.src}`,
			);
		}

		assert.ok(
			manifest.icons.some(
				(i) => i.sizes === "192x192" && i.purpose === "any",
			),
		);
		assert.ok(
			manifest.icons.some(
				(i) => i.sizes === "512x512" && i.purpose === "maskable",
			),
		);
	});
});
