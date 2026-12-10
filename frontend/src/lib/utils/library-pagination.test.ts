import assert from "node:assert/strict";
import { describe, it } from "node:test";
import {
	MAX_LIBRARY_LIMIT,
	getGridColumns,
	getLimitOptions,
} from "./library-pagination.ts";

describe("getGridColumns", () => {
	it("maps every Tailwind breakpoint to the library poster grid columns", () => {
		assert.equal(getGridColumns(375), 2);
		assert.equal(getGridColumns(639), 2);
		assert.equal(getGridColumns(640), 3);
		assert.equal(getGridColumns(768), 4);
		assert.equal(getGridColumns(1024), 5);
		assert.equal(getGridColumns(1280), 7);
		assert.equal(getGridColumns(1536), 9);
		assert.equal(getGridColumns(2560), 9);
	});
});

describe("getLimitOptions", () => {
	it("returns exact full-row multiples capped at MAX_LIBRARY_LIMIT for every column count", () => {
		for (const cols of [2, 3, 4, 5, 7, 9]) {
			const options = getLimitOptions(cols);
			assert.equal(options.length, 4, `expected 4 options for ${cols} columns`);
			for (const opt of options) {
				assert.equal(opt.value % cols, 0, `${opt.value} must be a multiple of ${cols}`);
				assert.equal(opt.value, opt.rows * cols);
				assert.ok(opt.value >= cols && opt.value <= MAX_LIBRARY_LIMIT);
			}
		}
	});

	it("computes expected counts for 9-column 2xl displays", () => {
		assert.deepEqual(
			getLimitOptions(9).map((o) => o.value),
			[27, 45, 72, 99],
		);
	});

	it("computes expected counts for 5-column lg displays", () => {
		assert.deepEqual(
			getLimitOptions(5).map((o) => o.value),
			[25, 50, 70, 95],
		);
	});
});
