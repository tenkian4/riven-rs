import type { ActivityPage } from "#lib/gql/schema.js";

export type { ActivityEvent, ActivityKind } from "#lib/gql/schema.js";

export const ACTIVITY_QUERY = `
    query Activity(
        $kinds: [ActivityKind!]
        $search: String
        $mediaItemId: Int
        $page: Int!
        $pageSize: Int
    ) {
        activityEvents(
            kinds: $kinds
            search: $search
            mediaItemId: $mediaItemId
            page: $page
            pageSize: $pageSize
        ) {
            total
            page
            pageSize
            items {
                id
                at
                kind
                mediaItemId
                itemType
                title
                seasonNumber
                episodeNumber
                detail
                linkType
                tmdbId
                tvdbId
            }
        }
    }
`;

export type ActivityResponse = { activityEvents: ActivityPage };
