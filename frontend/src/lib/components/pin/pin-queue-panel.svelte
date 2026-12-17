<script lang="ts">
    import { page } from "$app/state";
    import { toast } from "svelte-sonner";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { can } from "#lib/permissions.js";
    import { formatBytes } from "#lib/helpers.js";
    import { formatLibrarySourceProviders } from "#lib/utils/library-list.js";
    import { formatPinSpeedMbps, PinSpeedTracker } from "#lib/utils/pin-speed.js";
    import {
        fetchPinQueue,
        pinFilesystemEntries,
        unpinFilesystemEntries,
        type PinQueueItem
    } from "#lib/services/pin.js";
    import AlertCircle from "@lucide/svelte/icons/alert-circle";
    import Clock from "@lucide/svelte/icons/clock";
    import HardDrive from "@lucide/svelte/icons/hard-drive";
    import Loader2 from "@lucide/svelte/icons/loader-2";
    import RefreshCw from "@lucide/svelte/icons/refresh-cw";
    import X from "@lucide/svelte/icons/x";

    let {
        paused = false,
        compact = false,
        onChanged
    }: {
        paused?: boolean;
        compact?: boolean;
        onChanged?: () => unknown | Promise<unknown>;
    } = $props();

    const canManageSettings = $derived(can(page.data.permissions, "MANAGE_SETTINGS"));

    let items = $state<PinQueueItem[]>([]);
    let loading = $state(true);
    let busyIds = $state<Set<number>>(new Set());
    const speedTracker = new PinSpeedTracker();
    let speeds = $state<Record<number, number | null>>({});

    const pinningCount = $derived(items.filter((i) => i.pinState === "pinning").length);
    const queuedCount = $derived(items.filter((i) => i.pinState === "queued").length);
    const failedCount = $derived(items.filter((i) => i.pinState === "failed").length);

    function formatItemTitle(item: PinQueueItem): string {
        if (item.itemType.toLowerCase() === "episode" && item.seasonNumber != null && item.episodeNumber != null) {
            const tag = `S${String(item.seasonNumber).padStart(2, "0")}E${String(item.episodeNumber).padStart(2, "0")}`;
            return item.showTitle ? `${item.showTitle} · ${tag} · ${item.title}` : `${tag} · ${item.title}`;
        }
        return item.title;
    }

    async function loadQueue() {
        if (!canManageSettings) return;
        try {
            const next = await fetchPinQueue(100);
            const activeIds = new Set<number | string>();
            const nextSpeeds: Record<number, number | null> = {};
            for (const item of next) {
                if (item.pinState === "pinning") {
                    activeIds.add(item.entryId);
                    nextSpeeds[item.entryId] = speedTracker.observe(item.entryId, item.pinnedBytes);
                }
            }
            speedTracker.prune(activeIds);
            speeds = nextSpeeds;
            items = next;
        } catch {
            // Non-critical: keep previous snapshot on transient poll failure.
        } finally {
            loading = false;
        }
    }

    $effect(() => {
        if (!canManageSettings) return;
        void loadQueue();
        if (paused) return;
        const intervalMs = pinningCount > 0 || queuedCount > 0 ? 3000 : 10000;
        const timer = setInterval(() => {
            void loadQueue();
        }, intervalMs);
        return () => clearInterval(timer);
    });

    async function handleRetry(entryId: number) {
        const nextBusy = new Set(busyIds);
        nextBusy.add(entryId);
        busyIds = nextBusy;
        try {
            await pinFilesystemEntries([entryId]);
            toast.success("Re-queued pin download");
            await loadQueue();
            await onChanged?.();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Failed to retry pin");
        } finally {
            const after = new Set(busyIds);
            after.delete(entryId);
            busyIds = after;
        }
    }

    async function handleCancel(entryId: number) {
        const nextBusy = new Set(busyIds);
        nextBusy.add(entryId);
        busyIds = nextBusy;
        try {
            await unpinFilesystemEntries([entryId]);
            toast.success("Removed from pin queue");
            await loadQueue();
            await onChanged?.();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Failed to cancel pin");
        } finally {
            const after = new Set(busyIds);
            after.delete(entryId);
            busyIds = after;
        }
    }
</script>

{#if canManageSettings}
    <section
        class={compact
            ? "space-y-3"
            : "border-border bg-card/50 space-y-3 rounded-xl border p-4"}>
        <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex items-center gap-2">
                <HardDrive class="text-primary h-4 w-4" />
                <h2 class="text-base font-semibold tracking-tight">Pin Queue</h2>
                {#if pinningCount > 0}
                    <Badge
                        variant="secondary"
                        class="border-primary/40 bg-primary/15 text-primary border text-xs">
                        {pinningCount} downloading
                    </Badge>
                {/if}
                {#if queuedCount > 0}
                    <Badge variant="outline" class="text-xs">
                        {queuedCount} queued
                    </Badge>
                {/if}
                {#if failedCount > 0}
                    <Badge
                        variant="secondary"
                        class="border-destructive/40 bg-destructive/10 text-destructive border text-xs">
                        {failedCount} failed
                    </Badge>
                {/if}
            </div>
            <Button
                type="button"
                variant="ghost"
                size="sm"
                onclick={() => void loadQueue()}
                class="text-muted-foreground h-7 gap-1.5 px-2 text-xs">
                <RefreshCw class="h-3 w-3" />
                Refresh
            </Button>
        </div>

        {#if loading}
            <div class="text-muted-foreground flex items-center gap-2 py-2 text-xs">
                <Loader2 class="h-3.5 w-3.5 animate-spin" />
                Loading pin queue…
            </div>
        {:else if items.length === 0}
            <p class="text-muted-foreground py-1 text-xs">
                No active, queued, or failed pin downloads.
            </p>
        {:else}
            <div class="divide-border divide-y rounded-lg border">
                {#each items as item (item.entryId)}
                    {@const isBusy = busyIds.has(item.entryId)}
                    {@const pct =
                        item.fileSize > 0
                            ? Math.min(99, Math.round((item.pinnedBytes / item.fileSize) * 100))
                            : 0}
                    {@const speedLabel = formatPinSpeedMbps(speeds[item.entryId])}
                    {@const sources = formatLibrarySourceProviders(item.provider)}
                    <div class="space-y-2 p-3">
                        <div class="flex flex-wrap items-center justify-between gap-2">
                            <div class="min-w-0 flex-1">
                                <div class="flex flex-wrap items-center gap-2">
                                    <span class="truncate text-sm font-medium">
                                        {formatItemTitle(item)}
                                    </span>
                                    {#each sources as src (src)}
                                        <Badge variant="outline" class="font-mono text-[10px]">
                                            {src}
                                        </Badge>
                                    {/each}
                                </div>
                                {#if item.pinState === "failed" && item.pinError}
                                    <p class="text-destructive mt-0.5 text-xs">
                                        {item.pinError}
                                    </p>
                                {/if}
                            </div>

                            <div class="flex shrink-0 items-center gap-2">
                                {#if item.pinState === "pinning"}
                                    <Badge
                                        variant="secondary"
                                        class="border-primary/40 text-primary gap-1 border font-mono text-xs">
                                        <Loader2 class="h-3 w-3 animate-spin" />
                                        {pct}%{#if speedLabel} · {speedLabel}{/if}
                                    </Badge>
                                {:else if item.pinState === "queued"}
                                    <Badge
                                        variant="outline"
                                        class="text-muted-foreground gap-1 text-xs">
                                        <Clock class="h-3 w-3" />
                                        Queued · {formatBytes(item.fileSize)}
                                    </Badge>
                                {:else}
                                    <Badge
                                        variant="secondary"
                                        class="border-destructive/40 bg-destructive/10 text-destructive gap-1 border text-xs">
                                        <AlertCircle class="h-3 w-3" />
                                        Failed
                                    </Badge>
                                    <Button
                                        type="button"
                                        variant="outline"
                                        size="sm"
                                        disabled={isBusy}
                                        onclick={() => handleRetry(item.entryId)}
                                        class="h-7 gap-1 px-2 text-xs">
                                        <RefreshCw class="h-3 w-3" />
                                        Retry
                                    </Button>
                                {/if}
                                <Button
                                    type="button"
                                    variant="ghost"
                                    size="icon"
                                    disabled={isBusy}
                                    aria-label="Cancel pin for {item.title}"
                                    title="Cancel / remove from queue"
                                    onclick={() => handleCancel(item.entryId)}
                                    class="text-muted-foreground hover:text-destructive h-7 w-7">
                                    {#if isBusy}
                                        <Loader2 class="h-3.5 w-3.5 animate-spin" />
                                    {:else}
                                        <X class="h-3.5 w-3.5" />
                                    {/if}
                                </Button>
                            </div>
                        </div>

                        {#if item.pinState === "pinning"}
                            <div class="space-y-1">
                                <div class="bg-muted h-1.5 w-full overflow-hidden rounded-full">
                                    <div
                                        class="bg-primary h-full transition-all duration-300"
                                        style="width: {pct}%">
                                    </div>
                                </div>
                                <div
                                    class="text-muted-foreground flex justify-between font-mono text-[11px]">
                                    <span>
                                        {formatBytes(item.pinnedBytes)} / {formatBytes(
                                            item.fileSize
                                        )}
                                    </span>
                                    <span>
                                        {pct}%{#if speedLabel} · {speedLabel}{/if}
                                    </span>
                                </div>
                            </div>
                        {/if}
                    </div>
                {/each}
            </div>
        {/if}
    </section>
{/if}
