/** One outbound link in a title's "More Details" panel. */
export interface ExternalLink {
	label: string;
	href: string;
}

interface Source {
	label: string;
	href: (id: string, mediaType: "movie" | "tv") => string | null;
}

const isHttpUrl = (value: string) => /^https?:\/\//i.test(value);

/**
 * How each `externalIds` source the backend returns turns into a link. TMDB
 * movies come back with imdb/facebook/instagram/twitter/wikidata; TVDB shows with
 * imdb/official/tmdb (plus `tms (zap2it)`, which has no public page, so it is
 * deliberately absent). Sources not listed here are skipped.
 */
const SOURCES: Record<string, Source> = {
	imdb: {
		label: "IMDb",
		href: (id) => `https://www.imdb.com/title/${encodeURIComponent(id)}/`,
	},
	tmdb: {
		label: "TMDB",
		href: (id, type) =>
			`https://www.themoviedb.org/${type}/${encodeURIComponent(id)}`,
	},
	facebook: {
		label: "Facebook",
		href: (id) => `https://www.facebook.com/${encodeURIComponent(id)}`,
	},
	instagram: {
		label: "Instagram",
		href: (id) => `https://www.instagram.com/${encodeURIComponent(id)}`,
	},
	twitter: {
		label: "X",
		href: (id) => `https://x.com/${encodeURIComponent(id)}`,
	},
	wikidata: {
		label: "Wikidata",
		href: (id) => `https://www.wikidata.org/wiki/${encodeURIComponent(id)}`,
	},
	// TVDB's "official" id is the site's full URL, not an id.
	official: {
		label: "Official site",
		href: (id) => (isHttpUrl(id) ? id : null),
	},
};

/** The links for a title's `externalIds`, one per known source, in the order given. */
export function externalLinks(
	ids: readonly { source: string; id: string }[],
	mediaType: "movie" | "tv",
): ExternalLink[] {
	const links: ExternalLink[] = [];
	const seen = new Set<string>();
	for (const { source, id } of ids) {
		const known = SOURCES[source.toLowerCase()];
		if (!known || !id || seen.has(known.label)) continue;
		const href = known.href(id, mediaType);
		if (!href) continue;
		seen.add(known.label);
		links.push({ label: known.label, href });
	}
	return links;
}

/**
 * The title's homepage as a link. For shows the backend falls back to the
 * TheTVDB page, which "Website" would misdescribe.
 */
export function homepageLink(homepage: string | null | undefined): ExternalLink | null {
	if (!homepage || !isHttpUrl(homepage)) return null;
	try {
		const host = new URL(homepage).hostname.replace(/^www\./, "");
		return { label: host === "thetvdb.com" ? "TheTVDB" : "Website", href: homepage };
	} catch {
		return null;
	}
}
