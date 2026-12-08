import type { BlacklistedStreamPage } from "#lib/gql/schema.js";

export type { BlacklistedStream } from "#lib/gql/schema.js";

export const BLACKLISTED_STREAMS_QUERY = `
    query BlacklistedStreams($search: String, $permanent: Boolean, $page: Int!, $pageSize: Int) {
        blacklistedStreams(search: $search, permanent: $permanent, page: $page, pageSize: $pageSize) {
            total
            items {
                mediaItemId
                streamId
                itemTitle
                itemType
                seasonNumber
                episodeNumber
                infoHash
                releaseTitle
                rank
                fileSizeBytes
                permanent
            }
        }
    }
`;

export interface BlacklistedStreamsResponse {
	blacklistedStreams: Pick<BlacklistedStreamPage, "total" | "items">;
}

export const REMOVE_BLACKLISTED_STREAMS_MUTATION = `
    mutation RemoveBlacklistedStreams($entries: [BlacklistedStreamKey!]!, $retry: Boolean!) {
        removeBlacklistedStreams(entries: $entries, retry: $retry)
    }
`;

export interface RemoveBlacklistedStreamsResponse {
	removeBlacklistedStreams: number;
}
