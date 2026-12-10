// Shared bits for the dashboard insight cards.

/** Ordered categorical palette for multi-series charts (providers, content types, NNTP hosts). */
export const VIZ_SERIES = [
	"var(--viz-1)",
	"var(--viz-2)",
	"var(--viz-3)",
	"var(--viz-4)",
	"var(--chart-1)",
	"var(--chart-2)",
	"var(--chart-3)",
	"var(--viz-other)"
] as const;

export const vizColor = (index: number): string => VIZ_SERIES[index % VIZ_SERIES.length];

/** A source keeps its colour by name, whatever else is on screen. */
const SOURCE_COLORS: Record<string, string> = {
	usenet: "var(--viz-1)",
	alldebrid: "var(--viz-2)",
	realdebrid: "var(--viz-3)",
	torbox: "var(--viz-4)",
	premiumize: "var(--chart-1)",
	debridlink: "var(--chart-2)",
	stremthru: "var(--viz-other)"
};

export const sourceColor = (source: string): string =>
	SOURCE_COLORS[source.toLowerCase()] ?? "var(--viz-other)";

export const SOURCE_LABELS: Record<string, string> = {
	usenet: "Usenet",
	alldebrid: "AllDebrid",
	realdebrid: "Real-Debrid",
	torbox: "TorBox",
	premiumize: "Premiumize",
	debridlink: "Debrid-Link",
	stremthru: "Debrid"
};

export const sourceLabel = (source: string): string =>
	SOURCE_LABELS[source.toLowerCase()] ?? source;

/** `90` → "1.5 h", `0.05` → "3 min", `70` → "2.9 d". */
export function formatDuration(hours: number | null | undefined): string {
	if (hours === null || hours === undefined || !Number.isFinite(hours)) return "—";
	if (hours < 1) return `${Math.max(1, Math.round(hours * 60))} min`;
	if (hours < 48) return `${Number(hours.toFixed(1))} h`;
	return `${Number((hours / 24).toFixed(1))} d`;
}

/** 1.2 TB style sizes, in decimal units like the disk and debrid dashboards use. */
export function formatSize(bytes: number): string {
	const units = ["B", "KB", "MB", "GB", "TB", "PB"];
	let value = bytes;
	let unit = 0;
	while (value >= 1000 && unit < units.length - 1) {
		value /= 1000;
		unit += 1;
	}
	return `${value >= 100 || unit === 0 ? Math.round(value) : Number(value.toFixed(1))} ${units[unit]}`;
}
