import { createScopedLogger } from "#lib/logger.js";
import { getYearFromISO } from "#lib/utils/date.js";

// Shared by the load (initial fetch) and the page (live refresh).

const logger = createScopedLogger("library");

export interface GqlMediaItem {
	id: number;
	itemType: string;
	title: string;
	state: string;
	tmdbId?: string | null;
	tvdbId?: string | null;
	parentId?: number | null;
	posterPath?: string | null;
	airedAt?: string | null;
	createdAt: string;
	fileSizeBytes?: number | null;
	pinState: string;
	pinnedCount: number;
	mediaEntryCount: number;
	pinnedBytes: number;
	sourceProviders?: string | null;
	addedBy?: string | null;
	network?: string | null;
	seasonNumber?: number | null;
	episodeNumber?: number | null;
	showId?: number | null;
	showTitle?: string | null;
	showTmdbId?: string | null;
	showTvdbId?: string | null;
	showPosterPath?: string | null;
}

export interface GqlItemsPage {
	items: GqlMediaItem[];
	page: number;
	limit: number;
	totalItems: number;
	totalPages: number;
}

export const ITEMS_QUERY = `
    query GetItems(
        $page: Int
        $limit: Int
        $sort: String
        $types: [MediaItemType!]
        $search: String
        $states: [MediaItemState!]
        $pinFilter: String
    ) {
        items(page: $page, limit: $limit, sort: $sort, types: $types, search: $search, states: $states, pinFilter: $pinFilter) {
            items {
                id
                itemType
                title
                state
                tmdbId
                tvdbId
                parentId
                posterPath
                airedAt
                createdAt
                fileSizeBytes
                pinState
                pinnedCount
                mediaEntryCount
                pinnedBytes
                sourceProviders
                addedBy
                network
                seasonNumber
                episodeNumber
                showId
                showTitle
                showTmdbId
                showTvdbId
                showPosterPath
            }
            page
            limit
            totalItems
            totalPages
        }
    }
`;

/** The id of every item the library would list across all its pages. */
export const ITEM_IDS_QUERY = `
    query ItemIds($types: [MediaItemType!], $search: String, $states: [MediaItemState!], $pinFilter: String) {
        itemIds(types: $types, search: $search, states: $states, pinFilter: $pinFilter)
    }
`;

const SORTS = [
	"title_asc",
	"title_desc",
	"date_asc",
	"date_desc",
	"released_asc",
	"released_desc",
	"size_asc",
	"size_desc",
];

export type LibrarySearch = {
	page: number;
	limit: number;
	sort: string;
	type: string[];
	states: string[];
	search: string;
	pinFilter: "all" | "pinned" | "virtual";
};

/** Library filters from the URL, with defaults for missing/invalid values. */
export function parseLibrarySearch(params: URLSearchParams): LibrarySearch {
	const int = (key: string, fallback: number, max = Infinity) => {
		const n = Number(params.get(key));
		return Number.isInteger(n) && n >= 1 && n <= max ? n : fallback;
	};
	const sort = params.get("sort") ?? "";
	const type = params.getAll("type").filter(Boolean);
	const states = params.getAll("states").filter(Boolean);
	const rawPin = params.get("storage") ?? "all";
	const pinFilter: "all" | "pinned" | "virtual" =
		rawPin === "pinned" || rawPin === "virtual" ? rawPin : "all";

	return {
		page: int("page", 1),
		limit: int("limit", 24, 100),
		sort: SORTS.includes(sort) ? sort : "date_desc",
		type: type.length ? type : ["movie", "show"],
		states: states.length ? states : ["All"],
		search: params.get("search") ?? "",
		pinFilter,
	};
}

/** GraphQL variables for ITEMS_QUERY ("All" means no state filter). */
export function itemsQueryVariables(search: LibrarySearch) {
	const states = search.states.filter((s) => s !== "All");
	return {
		page: search.page,
		limit: search.limit,
		sort: search.sort,
		types: search.type.map((t) => t.toUpperCase()),
		search: search.search || undefined,
		states: states.length > 0 ? states : undefined,
		pinFilter: search.pinFilter !== "all" ? search.pinFilter : undefined,
	};
}

export function transformItems(items: GqlMediaItem[]) {
	return items.map((item) => {
		const rawType = item.itemType.toLowerCase();
		let id: string | number | null = null;
		let indexer: "tmdb" | "tvdb" = "tmdb";
		let mediaPageType = rawType === "show" ? "tv" : rawType;
		let posterPath = item.posterPath;
		const detailParams = new URLSearchParams();

		if (rawType === "movie") {
			id = item.tmdbId ?? null;
		} else if (rawType === "show") {
			id = item.tvdbId ?? null;
			indexer = "tvdb";
		} else if (rawType === "season" || rawType === "episode") {
			id = item.showTvdbId ?? item.showTmdbId ?? null;
			indexer = item.showTvdbId ? "tvdb" : "tmdb";
			mediaPageType = "tv";
			posterPath = item.showPosterPath ?? item.posterPath;
			if (item.seasonNumber != null) {
				detailParams.set("season", item.seasonNumber.toString());
			}
			if (item.episodeNumber != null) {
				detailParams.set("episode", item.episodeNumber.toString());
			}
		}

		if (!id) {
			logger.warn(
				`Rendering item "${item.title}" (id: ${item.id}, type: ${item.itemType}) without a details link: missing external ID`,
			);
		}

		return {
			id,
			title: item.title,
			state: item.state,
			posterPath,
			mediaType: mediaPageType,
			rawType,
			year: getYearFromISO(item.airedAt) ?? "N/A",
			airedAt: item.airedAt ?? null,
			createdAt: item.createdAt,
			fileSizeBytes: item.fileSizeBytes ?? null,
			pinState: item.pinState ?? "unpinned",
			pinnedCount: item.pinnedCount ?? 0,
			mediaEntryCount: item.mediaEntryCount ?? 0,
			pinnedBytes: item.pinnedBytes ?? 0,
			sourceProviders: item.sourceProviders ?? null,
			addedBy: item.addedBy ?? null,
			network: item.network ?? null,
			seasonNumber: item.seasonNumber ?? null,
			episodeNumber: item.episodeNumber ?? null,
			showId: item.showId ?? null,
			showTitle: item.showTitle ?? null,
			indexer,
			type: mediaPageType,
			detailsQuery: detailParams.toString(),
			badge:
				rawType === "season"
					? { text: "Season", variant: "default" }
					: rawType === "episode"
						? { text: "Episode", variant: "default" }
						: undefined,
			rivenId: item.id,
		};
	});
}

export type LibraryItem = ReturnType<typeof transformItems>[number];
