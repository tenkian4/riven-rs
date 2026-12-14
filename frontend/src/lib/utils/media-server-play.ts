const DISPLAY_NAMES: Record<string, string> = {
	plex: "Plex",
	jellyfin: "Jellyfin",
	emby: "Emby",
};

/** Capitalized label for a configured media-server plugin name. */
export function formatMediaServerName(provider: string): string {
	const trimmed = provider.trim();
	if (!trimmed) return "Media Server";
	const known = DISPLAY_NAMES[trimmed.toLowerCase()];
	if (known) return known;
	return trimmed.charAt(0).toUpperCase() + trimmed.slice(1);
}

/** Button text stating which configured service will open externally. */
export function formatMediaServerPlayLabel(
	providers: readonly string[] | null | undefined,
): string {
	if (!providers || providers.length === 0) return "Play";
	if (providers.length === 1) {
		return `Play on ${formatMediaServerName(providers[0])}`;
	}
	return "Play on Media Server";
}

/** Restrict external navigation URLs to explicit HTTP(S) schemes. */
export function isSafeHttpUrl(url: string | null | undefined): url is string {
	if (!url) return false;
	return /^https?:\/\//i.test(url.trim());
}
