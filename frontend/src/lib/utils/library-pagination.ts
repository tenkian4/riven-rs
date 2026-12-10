export const MAX_LIBRARY_LIMIT = 100;
const TARGET_LIMITS = [24, 48, 72, 96] as const;

export interface LimitOption {
	value: number;
	rows: number;
}

/** Matches the responsive poster grid columns in the Library page. */
export function getGridColumns(width: number): number {
	if (width >= 1536) return 9; // 2xl
	if (width >= 1280) return 7; // xl
	if (width >= 1024) return 5; // lg
	if (width >= 768) return 4; // md
	if (width >= 640) return 3; // sm
	return 2;
}

/**
 * Returns full-row per-page options for the given column count, capped at
 * `MAX_LIBRARY_LIMIT` so every page fills complete rows without stragglers.
 */
export function getLimitOptions(cols: number): LimitOption[] {
	const safeCols = Math.max(1, Math.floor(cols));
	const maxRows = Math.max(1, Math.floor(MAX_LIBRARY_LIMIT / safeCols));
	const seen = new Set<number>();
	const options: LimitOption[] = [];
	for (const target of TARGET_LIMITS) {
		const rows = Math.max(1, Math.min(maxRows, Math.round(target / safeCols)));
		const value = rows * safeCols;
		if (!seen.has(value)) {
			seen.add(value);
			options.push({ value, rows });
		}
	}
	return options;
}
