import { error } from "@sveltejs/kit";
import { gqlClient } from "#lib/graphql-client.js";
import type { CalendarApiEntry } from "#lib/utils/calendar-view.js";
import type { PageLoad } from "./$types";

// Past releases stay on the calendar this long, so one that aired or hit
// streaming without downloading is still there to notice.
const HISTORY_DAYS = 30;

const CALENDAR_QUERY = `
    query Calendar($limit: Int, $historyDays: Int) {
        calendar(limit: $limit, historyDays: $historyDays) {
            itemId
            showTitle
            episodeTitle
            itemType
            airedAt
            airedAtUtc
            streamingAt
            season
            episode
            tmdbId
            tvdbId
            posterPath
            network
            lastState
        }
    }
`;

export const load = (async () => {
	try {
		const data = await gqlClient<{ calendar: CalendarApiEntry[] }>(
			CALENDAR_QUERY,
			{ limit: 250, historyDays: HISTORY_DAYS },
		);
		return { items: data.calendar ?? [] };
	} catch {
		error(500, "Unable to fetch calendar data");
	}
}) satisfies PageLoad;
