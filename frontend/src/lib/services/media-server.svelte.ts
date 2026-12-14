import { gqlClient } from "#lib/graphql-client.js";

const MEDIA_SERVER_PROVIDERS_QUERY = `query MediaServerProviders { mediaServerProviders }`;
const MEDIA_SERVER_DEEP_LINK_QUERY = `query MediaServerDeepLink($id: Int!) { mediaServerDeepLink(mediaItemId: $id) }`;

let cachedProviders = $state<string[] | null>(null);
let inflightProviders: Promise<string[]> | null = null;

/** Active, valid media-server plugins (`["plex"]`, `["jellyfin"]`, ...), or `null` while loading. */
export function getMediaServerProviders(): string[] | null {
	return cachedProviders;
}

/** Load configured media-server providers once and share the result across components. */
export async function ensureMediaServerProviders(): Promise<string[]> {
	if (cachedProviders !== null) return cachedProviders;
	if (!inflightProviders) {
		inflightProviders = gqlClient<{ mediaServerProviders: string[] }>(
			MEDIA_SERVER_PROVIDERS_QUERY,
		)
			.then((res) => {
				cachedProviders = res.mediaServerProviders ?? [];
				return cachedProviders;
			})
			.catch(() => {
				cachedProviders = [];
				return cachedProviders;
			})
			.finally(() => {
				inflightProviders = null;
			});
	}
	return inflightProviders;
}

export async function fetchMediaServerDeepLink(
	mediaItemId: number,
): Promise<string | null> {
	const result = await gqlClient<{ mediaServerDeepLink: string | null }>(
		MEDIA_SERVER_DEEP_LINK_QUERY,
		{ id: mediaItemId },
	);
	return result.mediaServerDeepLink;
}
