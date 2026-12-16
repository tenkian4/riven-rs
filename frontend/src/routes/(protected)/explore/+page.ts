import type { TmdbListItem } from "#lib/gql/schema.js";
import { logger } from "#lib/logger.js";
import { parseSearchQuery } from "#lib/search-parser.js";
import { fetchTmdbTrending } from "#lib/services/backend-metadata.js";
import type { PageLoad } from "./$types";

export const load: PageLoad = async ({ url }) => {
	const parsed = parseSearchQuery(url.searchParams.get("query") ?? "");
	let fallbackLuckyPool: TmdbListItem[] = [];

	try {
		const [trendingMovies, trendingTV] = await Promise.all([
			fetchTmdbTrending({ type: "movie", timeWindow: "week", page: 1 }),
			fetchTmdbTrending({ type: "tv", timeWindow: "week", page: 1 }),
		]);
		fallbackLuckyPool = [...trendingMovies, ...trendingTV];
	} catch (err) {
		logger.error("Failed to fetch fallback feeling-lucky pool", err);
	}

	return {
		parsed,
		fallbackLuckyPool,
	};
};
