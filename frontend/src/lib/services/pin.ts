import { gqlClient } from "#lib/graphql-client.js";

export interface PinnedStorageSummary {
    pinDir: string;
    pinnedBytes: number;
    fileCount: number;
    maxPinBytes: number;
    minFreeBytes: number;
    diskTotalBytes: number;
    diskFreeBytes: number;
    maxConcurrentItems: number;
    parallelChunks: number;
}

export interface PinDirDiskSpace {
    path: string;
    diskTotalBytes: number;
    diskFreeBytes: number;
}

export interface PinActionResult {
    affectedCount: number;
    entryIds: number[];
}

export interface PinDirMigrationResult {
    newDir: string;
    movedCount: number;
    removedCount: number;
}

export type PinDirMigrationAction = "MOVE" | "DELETE_AND_UNPIN";

export interface PinQueueItem {
    entryId: number;
    mediaItemId: number;
    title: string;
    itemType: string;
    seasonNumber?: number | null;
    episodeNumber?: number | null;
    showTitle?: string | null;
    pinState: string;
    fileSize: number;
    pinnedBytes: number;
    pinError?: string | null;
    provider?: string | null;
    updatedAt?: string | null;
    pinPriority: number;
}

const PIN_QUEUE_QUERY = `
    query PinQueue($limit: Int) {
        pinQueue(limit: $limit) {
            entryId
            mediaItemId
            title
            itemType
            seasonNumber
            episodeNumber
            showTitle
            pinState
            fileSize
            pinnedBytes
            pinError
            provider
            updatedAt
            pinPriority
        }
    }
`;

const SET_PIN_CONCURRENCY_MUTATION = `
    mutation SetPinConcurrency($maxConcurrentItems: Int!) {
        setPinConcurrency(maxConcurrentItems: $maxConcurrentItems) {
            maxConcurrentItems
        }
    }
`;

const REORDER_PIN_QUEUE_MUTATION = `
    mutation ReorderPinQueue($entryIds: [Int!]!) {
        reorderPinQueue(entryIds: $entryIds) {
            affectedCount
            entryIds
        }
    }
`;

const PINNED_STORAGE_SUMMARY_QUERY = `
    query PinnedStorageSummary {
        pinnedStorageSummary {
            pinDir
            pinnedBytes
            fileCount
            maxPinBytes
            minFreeBytes
            diskTotalBytes
            diskFreeBytes
            maxConcurrentItems
            parallelChunks
        }
    }
`;

const PIN_DIR_DISK_SPACE_QUERY = `
    query PinDirDiskSpace($path: String!) {
        pinDirDiskSpace(path: $path) {
            path
            diskTotalBytes
            diskFreeBytes
        }
    }
`;

const PIN_FILESYSTEM_ENTRIES_MUTATION = `
    mutation PinFilesystemEntries($entryIds: [Int!]!) {
        pinFilesystemEntries(entryIds: $entryIds) {
            affectedCount
            entryIds
        }
    }
`;

const UNPIN_FILESYSTEM_ENTRIES_MUTATION = `
    mutation UnpinFilesystemEntries($entryIds: [Int!]!) {
        unpinFilesystemEntries(entryIds: $entryIds) {
            affectedCount
            entryIds
        }
    }
`;

const PIN_MEDIA_ITEMS_MUTATION = `
    mutation PinMediaItems($ids: [Int!]!, $rankingProfile: String) {
        pinMediaItems(ids: $ids, rankingProfile: $rankingProfile) {
            affectedCount
            entryIds
        }
    }
`;

const UNPIN_MEDIA_ITEMS_MUTATION = `
    mutation UnpinMediaItems($ids: [Int!]!) {
        unpinMediaItems(ids: $ids) {
            affectedCount
            entryIds
        }
    }
`;

const MIGRATE_PIN_DIR_MUTATION = `
    mutation MigratePinDir($newDir: String!, $action: PinDirMigrationAction!) {
        migratePinDir(newDir: $newDir, action: $action) {
            newDir
            movedCount
            removedCount
        }
    }
`;

export async function fetchPinnedStorageSummary(): Promise<PinnedStorageSummary> {
    const data = await gqlClient<{ pinnedStorageSummary: PinnedStorageSummary }>(
        PINNED_STORAGE_SUMMARY_QUERY
    );
    return data.pinnedStorageSummary;
}

export async function fetchPinDirDiskSpace(path: string): Promise<PinDirDiskSpace> {
    const data = await gqlClient<{ pinDirDiskSpace: PinDirDiskSpace }>(
        PIN_DIR_DISK_SPACE_QUERY,
        { path }
    );
    return data.pinDirDiskSpace;
}

export async function pinFilesystemEntries(entryIds: number[]): Promise<PinActionResult> {
    const data = await gqlClient<{ pinFilesystemEntries: PinActionResult }>(
        PIN_FILESYSTEM_ENTRIES_MUTATION,
        { entryIds }
    );
    return data.pinFilesystemEntries;
}

export async function unpinFilesystemEntries(entryIds: number[]): Promise<PinActionResult> {
    const data = await gqlClient<{ unpinFilesystemEntries: PinActionResult }>(
        UNPIN_FILESYSTEM_ENTRIES_MUTATION,
        { entryIds }
    );
    return data.unpinFilesystemEntries;
}

export async function pinMediaItems(
    ids: number[],
    rankingProfile?: string | null
): Promise<PinActionResult> {
    const data = await gqlClient<{ pinMediaItems: PinActionResult }>(
        PIN_MEDIA_ITEMS_MUTATION,
        {
            ids,
            rankingProfile: rankingProfile || undefined
        }
    );
    return data.pinMediaItems;
}

export async function unpinMediaItems(ids: number[]): Promise<PinActionResult> {
    const data = await gqlClient<{ unpinMediaItems: PinActionResult }>(
        UNPIN_MEDIA_ITEMS_MUTATION,
        { ids }
    );
    return data.unpinMediaItems;
}

export async function migratePinDir(
    newDir: string,
    action: PinDirMigrationAction
): Promise<PinDirMigrationResult> {
    const data = await gqlClient<{ migratePinDir: PinDirMigrationResult }>(
        MIGRATE_PIN_DIR_MUTATION,
        { newDir, action }
    );
    return data.migratePinDir;
}

export async function fetchPinQueue(limit = 100): Promise<PinQueueItem[]> {
    const data = await gqlClient<{ pinQueue: PinQueueItem[] }>(PIN_QUEUE_QUERY, { limit });
    return data.pinQueue;
}

export async function setPinConcurrency(maxConcurrentItems: number): Promise<number> {
    const data = await gqlClient<{ setPinConcurrency: { maxConcurrentItems: number } }>(
        SET_PIN_CONCURRENCY_MUTATION,
        { maxConcurrentItems }
    );
    return data.setPinConcurrency.maxConcurrentItems;
}

export async function reorderPinQueue(entryIds: number[]): Promise<PinActionResult> {
    const data = await gqlClient<{ reorderPinQueue: PinActionResult }>(
        REORDER_PIN_QUEUE_MUTATION,
        { entryIds }
    );
    return data.reorderPinQueue;
}
