import type {
	QueueJob,
	QueueJobPage,
	QueueSummary,
	QueueThroughput,
} from "#lib/gql/schema.js";

export const QUEUES_QUERY = `
    query Queues {
        queues {
            name
            pending
            scheduled
            running
            done
            dead
            workers
        }
    }
`;

const JOB_FIELDS = `
    id
    queue
    state
    attempts
    maxAttempts
    runAt
    lockedBy
    lockedAt
    doneAt
    result
    payload
`;

export const QUEUE_JOBS_QUERY = `
    query QueueJobs($queue: String!, $state: QueueJobState!, $page: Int!, $pageSize: Int) {
        queueJobs(queue: $queue, state: $state, page: $page, pageSize: $pageSize) {
            total
            jobs { ${JOB_FIELDS} }
        }
    }
`;

export type QueuesResponse = { queues: QueueSummary[] };
export type QueueJobsResponse = { queueJobs: QueueJobPage };
export type { QueueJob };

export const QUEUE_THROUGHPUT_QUERY = `
    query QueueThroughput($window: ThroughputWindow!) {
        queueThroughput(window: $window) {
            completed
            failed
            bucketSeconds
            recordingSince
            points { at completed failed }
        }
    }
`;
export type QueueThroughputResponse = { queueThroughput: QueueThroughput };
