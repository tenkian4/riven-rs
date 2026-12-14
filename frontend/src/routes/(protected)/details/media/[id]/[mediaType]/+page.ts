import type { PageLoad } from "./$types";
import type { MediaDetails } from "#lib/gql/schema.js";
import { error } from "@sveltejs/kit";
import { createScopedLogger } from "#lib/logger.js";
import { gqlClient } from "#lib/graphql-client.js";
import {
	fetchMovieDetails,
	fetchShowDetails,
} from "#lib/services/media-details.js";
import { resolveExternalId } from "#lib/services/backend-metadata.js";
import {
	MEDIA_ITEM_STATE_BY_TMDB_QUERY,
	MEDIA_ITEM_STATE_BY_TVDB_QUERY,
	RIVEN_DETAILS_FALLBACK_BY_TMDB_QUERY,
	RIVEN_DETAILS_FALLBACK_BY_TVDB_QUERY,
	type GqlMediaItemStateTree,
	type RivenMediaItem,
} from "#lib/services/riven-media.js";
import {
	buildFallbackMediaDetails,
	isUpstreamNotFoundError,
	type RivenFallbackItem,
} from "#lib/utils/media-details-fallback.js";

const logger = createScopedLogger("media-details");

export type { MediaDetails };

/** Riven's own view of the title, which the page renders alongside the metadata. */
async function rivenState(
	query: string,
	variables: Record<string, string>,
): Promise<RivenMediaItem | undefined> {
	return gqlClient<{
		mediaItemStateByTmdb?: GqlMediaItemStateTree | null;
		mediaItemStateByTvdb?: GqlMediaItemStateTree | null;
	}>(query, variables)
		.then(
			(data) =>
				data.mediaItemStateByTmdb ?? data.mediaItemStateByTvdb ?? undefined,
		)
		.catch(() => undefined);
}

async function fetchRivenFallback(
	query: string,
	variables: Record<string, string>,
): Promise<RivenFallbackItem | null> {
	return gqlClient<{
		mediaItemFullByTmdb?: RivenFallbackItem | null;
		mediaItemFullByTvdb?: RivenFallbackItem | null;
	}>(query, variables)
		.then(
			(data) => data.mediaItemFullByTmdb ?? data.mediaItemFullByTvdb ?? null,
		)
		.catch(() => null);
}

async function catchUpstream<T>(
	promise: Promise<T>,
): Promise<{ ok: true; data: T } | { ok: false; err: unknown }> {
	try {
		return { ok: true, data: await promise };
	} catch (err) {
		return { ok: false, err };
	}
}

function toRivenMediaItem(item: RivenFallbackItem): RivenMediaItem {
	return {
		id: item.id,
		state: (item.state ?? "Unknown") as RivenMediaItem["state"],
		imdbId: item.imdbId ?? null,
		tmdbId: item.tmdbId ?? null,
		tvdbId: item.tvdbId ?? null,
		addedBy: item.addedBy ?? null,
		seasons: item.seasons?.map((s) => ({
			id: s.id,
			seasonNumber: s.seasonNumber ?? null,
			state: (s.state ?? "Unknown") as RivenMediaItem["state"],
			isRequested: Boolean(s.isRequested),
			episodes: s.episodes?.map((e) => ({
				id: e.id,
				episodeNumber: e.episodeNumber ?? null,
				state: (e.state ?? "Unknown") as RivenMediaItem["state"],
			})),
		})),
	};
}

async function buildFallbackOrThrow(opts: {
	mediaType: "movie" | "tv";
	routeId: number;
	riven?: RivenMediaItem;
	fallbackQuery: string;
	fallbackVariables: Record<string, string>;
	resolvedTvdbId: number | null;
	upstreamErr: unknown;
}) {
	const fallbackItem = await fetchRivenFallback(
		opts.fallbackQuery,
		opts.fallbackVariables,
	);
	const effectiveRiven =
		opts.riven ?? (fallbackItem ? toRivenMediaItem(fallbackItem) : undefined);

	if (effectiveRiven) {
		const details = buildFallbackMediaDetails(
			fallbackItem ?? {
				id: effectiveRiven.id,
				imdbId: effectiveRiven.imdbId,
				tmdbId: effectiveRiven.tmdbId,
				tvdbId: effectiveRiven.tvdbId,
				state: effectiveRiven.state,
				addedBy: effectiveRiven.addedBy,
			},
			opts.mediaType,
			opts.routeId,
		);
		const tvdbNum = fallbackItem?.tvdbId ? Number(fallbackItem.tvdbId) : null;
		const resolvedTvdbId =
			opts.resolvedTvdbId ??
			(tvdbNum && !Number.isNaN(tvdbNum) ? tvdbNum : null);

		return {
			riven: effectiveRiven,
			rivenPending: false,
			resolvedTvdbId,
			metadataUnavailable: true,
			mediaDetails: { type: opts.mediaType, details },
		};
	}

	if (isUpstreamNotFoundError(opts.upstreamErr)) {
		error(
			404,
			opts.mediaType === "movie"
				? "Movie not found on TMDB."
				: "TV show not found on TVDB.",
		);
	}
	error(
		502,
		"Unable to load media details from upstream metadata provider. Please try again later.",
	);
}

export const load = (async ({ params, url }) => {
	const { id, mediaType } = params;

	if (mediaType !== "movie" && mediaType !== "tv") {
		error(400, "Invalid media type");
	}
	if (!id || Number.isNaN(Number(id))) {
		error(400, "Invalid ID");
	}

	try {
		if (mediaType === "movie") {
			// The route carries a TVDB id when it came from a TVDB-sourced credit
			// (e.g. a person's filmography); movies are always fetched by TMDB id.
			const isTvdbSource = url.searchParams.get("indexer") === "tvdb";
			let tmdbId = id;
			if (isTvdbSource) {
				const resolved = await resolveExternalId({
					from: "tvdb",
					to: "tmdb",
					id,
					mediaType: "movie",
				}).catch(() => null);

				if (!resolved?.resolved) {
					logger.warn(`Failed to resolve TVDB ID ${id} to TMDB ID`);
					return await buildFallbackOrThrow({
						mediaType: "movie",
						routeId: Number(id),
						fallbackQuery: RIVEN_DETAILS_FALLBACK_BY_TVDB_QUERY,
						fallbackVariables: { tvdbId: id },
						resolvedTvdbId: null,
						upstreamErr: new Error("Unable to resolve movie ID"),
					});
				}
				tmdbId = resolved.id;
			}

			const [upstream, riven] = await Promise.all([
				catchUpstream(fetchMovieDetails(Number(tmdbId))),
				rivenState(MEDIA_ITEM_STATE_BY_TMDB_QUERY, { tmdbId }),
			]);

			if (!upstream.ok) {
				logger.warn(
					`Failed to fetch TMDB movie details for ${tmdbId}:`,
					upstream.err,
				);
				return await buildFallbackOrThrow({
					mediaType: "movie",
					routeId: Number(tmdbId),
					riven,
					fallbackQuery: RIVEN_DETAILS_FALLBACK_BY_TMDB_QUERY,
					fallbackVariables: { tmdbId },
					resolvedTvdbId: null,
					upstreamErr: upstream.err,
				});
			}

			return {
				riven,
				rivenPending: false,
				resolvedTvdbId: null,
				metadataUnavailable: false,
				mediaDetails: { type: "movie" as const, details: upstream.data },
			};
		}

		// The route carries a TVDB id when it came from the library, a TMDB one
		// otherwise; shows are fetched by TVDB id either way.
		const isTvdbId = url.searchParams.get("indexer") === "tvdb";
		let tvdbId = Number(id);

		if (!isTvdbId) {
			const resolved = await resolveExternalId({
				from: "tmdb",
				to: "tvdb",
				id,
				mediaType: "tv",
			}).catch(() => null);

			if (!resolved?.resolved) {
				logger.warn(`Failed to resolve TMDB ID ${id} to TVDB ID`);
				return await buildFallbackOrThrow({
					mediaType: "tv",
					routeId: Number(id),
					fallbackQuery: RIVEN_DETAILS_FALLBACK_BY_TMDB_QUERY,
					fallbackVariables: { tmdbId: id },
					resolvedTvdbId: null,
					upstreamErr: new Error("Unable to resolve TV show ID"),
				});
			}
			tvdbId = Number(resolved.id);
		}

		const [upstream, riven] = await Promise.all([
			catchUpstream(fetchShowDetails(tvdbId, isTvdbId ? undefined : id)),
			rivenState(MEDIA_ITEM_STATE_BY_TVDB_QUERY, { tvdbId: String(tvdbId) }),
		]);

		if (!upstream.ok) {
			logger.warn(
				`Failed to fetch TVDB show details for ${tvdbId}:`,
				upstream.err,
			);
			return await buildFallbackOrThrow({
				mediaType: "tv",
				routeId: tvdbId,
				riven,
				fallbackQuery: RIVEN_DETAILS_FALLBACK_BY_TVDB_QUERY,
				fallbackVariables: { tvdbId: String(tvdbId) },
				resolvedTvdbId: tvdbId,
				upstreamErr: upstream.err,
			});
		}

		return {
			riven,
			rivenPending: false,
			resolvedTvdbId: tvdbId,
			metadataUnavailable: false,
			mediaDetails: { type: "tv" as const, details: upstream.data },
		};
	} catch (err) {
		// Re-throw SvelteKit errors (like 400, 404, 502) so they render the error page.
		if (err && typeof err === "object" && "status" in err && "body" in err) {
			throw err;
		}
		logger.error("Unexpected error loading media details:", err);
		error(500, "Internal Server Error loading media details");
	}
}) satisfies PageLoad;
