export interface LibraryListDisplayInput {
	rawType: string;
	indexer: "tmdb" | "tvdb";
	externalId: string | number | null | undefined;
	year?: string | number | null;
	airedAt?: string | null;
	network?: string | null;
	seasonNumber?: number | null;
	episodeNumber?: number | null;
	showTitle?: string | null;
}

/** Human-readable downloader/source labels from a comma-separated provider rollup. */
export function formatLibrarySourceProviders(raw: string | null | undefined): string[] {
	if (!raw) return [];
	const known: Record<string, string> = {
		usenet: "Usenet",
		alldebrid: "AllDebrid",
		realdebrid: "Real-Debrid",
		"real-debrid": "Real-Debrid",
		torbox: "TorBox",
		premiumize: "Premiumize",
		debridlink: "Debrid-Link",
		"debrid-link": "Debrid-Link",
		offcloud: "Offcloud",
		easydebrid: "EasyDebrid",
		stremthru: "Debrid",
	};
	const seen = new Set<string>();
	const out: string[] = [];
	for (const part of raw.split(",")) {
		const key = part.trim().toLowerCase();
		if (!key) continue;
		const label =
			known[key] ??
			key
				.split(/[_-]+/)
				.filter(Boolean)
				.map((w) => w.charAt(0).toUpperCase() + w.slice(1))
				.join(" ");
		if (!seen.has(label)) {
			seen.add(label);
			out.push(label);
		}
	}
	return out;
}

/** Human-readable media type badge label for a library list row. */
export function formatLibraryTypeLabel(rawType: string): string {
	switch (rawType.toLowerCase()) {
		case "movie":
			return "Movie";
		case "show":
			return "Show";
		case "season":
			return "Season";
		case "episode":
			return "Episode";
		default:
			return rawType || "Media";
	}
}

/** Secondary metadata line under the title in the library list view. */
export function formatLibraryRowSubtitle(item: LibraryListDisplayInput): string {
	const rawType = item.rawType.toLowerCase();
	const parts: string[] = [];

	if (rawType === "episode" && item.seasonNumber != null && item.episodeNumber != null) {
		const code = `S${String(item.seasonNumber).padStart(2, "0")}E${String(item.episodeNumber).padStart(2, "0")}`;
		parts.push(item.showTitle ? `${item.showTitle} · ${code}` : code);
	} else if (rawType === "season" && item.seasonNumber != null) {
		const code = item.seasonNumber === 0 ? "Specials" : `Season ${item.seasonNumber}`;
		parts.push(item.showTitle ? `${item.showTitle} · ${code}` : code);
	}

	if (item.externalId != null && String(item.externalId).trim()) {
		parts.push(`${item.indexer.toUpperCase()} ${item.externalId}`);
	}

	if (item.network?.trim()) {
		parts.push(item.network.trim());
	} else if (item.year && item.year !== "N/A") {
		parts.push(String(item.year));
	}

	return parts.join(" · ");
}

/** Formatted release date / year cell value for the library list view. */
export function formatLibraryReleaseDate(
	airedAt: string | null | undefined,
	year: string | number | null | undefined,
): string {
	if (airedAt?.trim()) return airedAt.trim();
	if (year && year !== "N/A") return String(year);
	return "—";
}

/** Formatted date-added (`YYYY-MM-DD`) cell value for the library list view. */
export function formatLibraryAddedDate(
	createdAt: string | null | undefined,
): string {
	if (!createdAt?.trim()) return "—";
	const parsed = new Date(createdAt.trim());
	if (Number.isNaN(parsed.getTime())) return "—";
	const year = parsed.getFullYear();
	const month = String(parsed.getMonth() + 1).padStart(2, "0");
	const day = String(parsed.getDate()).padStart(2, "0");
	return `${year}-${month}-${day}`;
}

/** Toggle a sortable column between its ascending and descending sort keys. */
export function toggleLibraryColumnSort(
	currentSort: string,
	ascKey: string,
	descKey: string,
	defaultOrder: "asc" | "desc" = "desc",
): string {
	if (currentSort === descKey) return ascKey;
	if (currentSort === ascKey) return descKey;
	return defaultOrder === "asc" ? ascKey : descKey;
}
