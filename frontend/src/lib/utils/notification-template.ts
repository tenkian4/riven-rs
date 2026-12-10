export type NotificationTemplateKind = "MOVIE" | "EPISODE";

export interface TemplateVariable {
	key: string;
	token: string;
	label: string;
	example: string;
	showOnly?: boolean;
}

const SHARED_VARIABLES: Omit<TemplateVariable, "example">[] = [
	{ key: "title", token: "{{title}}", label: "Title" },
	{ key: "year", token: "{{year}}", label: "Year" },
	{ key: "quality", token: "{{quality}}", label: "Quality" },
	{ key: "resolution", token: "{{resolution}}", label: "Resolution" },
	{ key: "release_group", token: "{{release_group}}", label: "Release group" },
	{ key: "downloader", token: "{{downloader}}", label: "Downloader" },
	{ key: "provider", token: "{{provider}}", label: "Provider" },
	{ key: "rating", token: "{{rating}}", label: "Rating" },
	{ key: "duration", token: "{{duration}}", label: "Duration" },
	{ key: "overview", token: "{{overview}}", label: "Overview" },
	{ key: "poster", token: "{{poster}}", label: "Poster URL" },
	{ key: "tmdb_link", token: "{{tmdb_link}}", label: "TMDB link" },
	{ key: "imdb_link", token: "{{imdb_link}}", label: "IMDb link" },
];

const SHOW_ONLY_VARIABLES: Omit<TemplateVariable, "example">[] = [
	{ key: "season", token: "{{season}}", label: "Season", showOnly: true },
	{ key: "episode", token: "{{episode}}", label: "Episode", showOnly: true },
	{
		key: "episode_title",
		token: "{{episode_title}}",
		label: "Episode title",
		showOnly: true,
	},
	{ key: "tvdb_link", token: "{{tvdb_link}}", label: "TVDB link", showOnly: true },
];

export const SAMPLE_MOVIE_VALUES: Record<string, string> = {
	title: "Blade Runner 2049",
	year: "2017",
	quality: "Remux",
	resolution: "2160p",
	release_group: "FraMeSToR",
	downloader: "Real-Debrid",
	provider: "Torrentio",
	rating: "8.0",
	duration: "164 min",
	overview:
		"Thirty years after the events of the first film, a new blade runner unearths a long-buried secret.",
	poster: "https://image.tmdb.org/t/p/w500/gajva2L0rPYkEWjzgFlBXCAVBE5.jpg",
	tmdb_link: "https://www.themoviedb.org/movie/335984",
	imdb_link: "https://www.imdb.com/title/tt1856101",
};

export const SAMPLE_EPISODE_VALUES: Record<string, string> = {
	title: "Severance",
	year: "2022",
	season: "02",
	episode: "04",
	episode_title: "Woe's Hollow",
	quality: "WEB-DL",
	resolution: "2160p",
	release_group: "FLUX",
	downloader: "NZBGet",
	provider: "Newznab",
	rating: "8.7",
	duration: "48 min",
	overview:
		"The Macrodata Refinement team ventures outdoors for an unusual corporate retreat.",
	poster: "https://image.tmdb.org/t/p/w500/pPHpeI2X1qEd1CS1SeyrdhZ4qnT.jpg",
	tmdb_link: "https://www.themoviedb.org/tv/95396",
	imdb_link: "https://www.imdb.com/title/tt11280740",
	tvdb_link: "https://thetvdb.com/dereferrer/series/371980",
};

export const DEFAULT_TEMPLATES: Record<
	NotificationTemplateKind,
	{ title: string; body: string }
> = {
	MOVIE: {
		title: "Downloaded: {{title}} ({{year}})",
		body: "{{quality}} {{resolution}} by {{release_group}} via {{downloader}}",
	},
	EPISODE: {
		title: "Downloaded: {{title}}",
		body: "{{episode_title}} S{{season}}E{{episode}} — {{quality}} {{resolution}}",
	},
};

export function getTemplateVariables(
	kind: NotificationTemplateKind,
): TemplateVariable[] {
	const samples = kind === "MOVIE" ? SAMPLE_MOVIE_VALUES : SAMPLE_EPISODE_VALUES;
	const defs =
		kind === "MOVIE"
			? SHARED_VARIABLES
			: [...SHOW_ONLY_VARIABLES, ...SHARED_VARIABLES];
	return defs.map((def) => ({
		...def,
		example: samples[def.key] ?? "",
	}));
}

/** Matches backend `render_template`: plain `{{key}}` substitution. */
export function renderNotificationTemplate(
	template: string,
	kind: NotificationTemplateKind,
): string {
	const vars = kind === "MOVIE" ? SAMPLE_MOVIE_VALUES : SAMPLE_EPISODE_VALUES;
	let result = template;
	for (const [key, value] of Object.entries(vars)) {
		result = result.replaceAll(`{{${key}}}`, value);
	}
	return result;
}

/** Inserts a token at `[start, end]` in `current` and returns the new text + caret position. */
export function insertTokenAtSelection(
	current: string,
	token: string,
	start: number,
	end: number,
): { value: string; caret: number } {
	const safeStart = Math.max(0, Math.min(start, current.length));
	const safeEnd = Math.max(safeStart, Math.min(end, current.length));
	const before = current.slice(0, safeStart);
	const after = current.slice(safeEnd);
	const needsLeadingSpace =
		before.length > 0 && !/[\s([\-/:—]$/.test(before);
	const inserted = `${needsLeadingSpace ? " " : ""}${token}`;
	return {
		value: `${before}${inserted}${after}`,
		caret: before.length + inserted.length,
	};
}
