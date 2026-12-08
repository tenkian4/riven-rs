import type { BlacklistedStreamPage } from "#lib/gql/schema.js";

export type { BlacklistedStream } from "#lib/gql/schema.js";

export const BLACKLISTED_STREAMS_QUERY = `
    query BlacklistedStreams(
        $search: String
        $permanent: Boolean
        $source: StreamSource
        $mediaItemId: Int
        $page: Int!
        $pageSize: Int
    ) {
        blacklistedStreams(
            search: $search
            permanent: $permanent
            source: $source
            mediaItemId: $mediaItemId
            page: $page
            pageSize: $pageSize
        ) {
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
                reason
                source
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

/** Removes every entry matching a filter: the "select all N" behind the page. */
export const REMOVE_BLACKLISTED_STREAMS_MATCHING_MUTATION = `
    mutation RemoveBlacklistedStreamsMatching(
        $search: String
        $permanent: Boolean
        $source: StreamSource
        $mediaItemId: Int
        $retry: Boolean!
    ) {
        removeBlacklistedStreamsMatching(
            search: $search
            permanent: $permanent
            source: $source
            mediaItemId: $mediaItemId
            retry: $retry
        )
    }
`;

export interface RemoveBlacklistedStreamsMatchingResponse {
	removeBlacklistedStreamsMatching: number;
}
