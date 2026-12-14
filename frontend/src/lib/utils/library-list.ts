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
