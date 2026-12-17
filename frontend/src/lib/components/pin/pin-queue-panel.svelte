<script lang="ts">
    import { page } from "$app/state";
    import { toast } from "svelte-sonner";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { can } from "#lib/permissions.js";
    import { formatBytes } from "#lib/helpers.js";
    import { formatLibrarySourceProviders } from "#lib/utils/library-list.js";
    import {
        formatPinSpeedMbps,
        PinSpeedTracker,
        summarizePinError
    } from "#lib/utils/pin-speed.js";
    import {
        fetchPinnedStorageSummary,
        fetchPinQueue,
        pinFilesystemEntries,
        reorderPinQueue,
        setPinConcurrency,
        unpinFilesystemEntries,
        type PinQueueItem
    } from "#lib/services/pin.js";
    import AlertCircle from "@lucide/svelte/icons/alert-circle";
    import ArrowDown from "@lucide/svelte/icons/arrow-down";
    import ArrowUp from "@lucide/svelte/icons/arrow-up";
    import ArrowUpToLine from "@lucide/svelte/icons/arrow-up-to-line";
    import ChevronDown from "@lucide/svelte/icons/chevron-down";
    import ChevronRight from "@lucide/svelte/icons/chevron-right";
    import Clock from "@lucide/svelte/icons/clock";
    import GripVertical from "@lucide/svelte/icons/grip-vertical";
    import HardDrive from "@lucide/svelte/icons/hard-drive";
    import Loader2 from "@lucide/svelte/icons/loader-2";
    import Minus from "@lucide/svelte/icons/minus";
    import Plus from "@lucide/svelte/icons/plus";
    import RefreshCw from "@lucide/svelte/icons/refresh-cw";
    import X from "@lucide/svelte/icons/x";

    const MAX_BW_SAMPLES = 60;
    const CHART_W = 680;
    const CHART_H = 72;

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
    let maxConcurrent = $state(2);
    let updatingConcurrency = $state(false);
    let reordering = $state(false);
    let draggingEntryId = $state<number | null>(null);
    let dragOverEntryId = $state<number | null>(null);
    let expandedErrorIds = $state<Set<number>>(new Set());

    function toggleErrorDetail(entryId: number) {
        const next = new Set(expandedErrorIds);
        if (next.has(entryId)) next.delete(entryId);
        else next.add(entryId);
        expandedErrorIds = next;
    }

    const speedTracker = new PinSpeedTracker();
    let speeds = $state<Record<number, number | null>>({});
    let bwHistory = $state<number[]>([]);

    const queueItems = $derived(
        items.filter((i) => i.pinState === "pinning" || i.pinState === "queued")
    );
    const failedItems = $derived(items.filter((i) => i.pinState === "failed"));
    const pinningCount = $derived(items.filter((i) => i.pinState === "pinning").length);
    const queuedCount = $derived(items.filter((i) => i.pinState === "queued").length);
    const failedCount = $derived(failedItems.length);

    const totalMbps = $derived.by(() => {
        let sum = 0;
        for (const item of queueItems) {
            if (item.pinState === "pinning") {
                const s = speeds[item.entryId];
                if (s && s > 0) sum += s;
            }
        }
        return sum;
    });

    const peakMbps = $derived(bwHistory.reduce((m, v) => (v > m ? v : m), 0));
    const chartScaleMax = $derived(Math.max(50, Math.ceil((peakMbps * 1.15) / 50) * 50));

    const chartPaths = $derived.by(() => {
        const pts = bwHistory.length >= 2 ? bwHistory : [0, totalMbps];
        const stepX = CHART_W / Math.max(1, pts.length - 1);
        const coords = pts.map((v, i) => {
            const x = i * stepX;
            const y = CHART_H - Math.min(1, Math.max(0, v / chartScaleMax)) * (CHART_H - 6) - 2;
            return { x, y };
        });
        const line = coords.map((c, i) => `${i === 0 ? "M" : "L"} ${c.x.toFixed(1)} ${c.y.toFixed(1)}`).join(" ");
        const area = `${line} L ${CHART_W} ${CHART_H} L 0 ${CHART_H} Z`;
        const last = coords[coords.length - 1];
        return { line, area, last };
    });

    function formatItemTitle(item: PinQueueItem): string {
        if (
            item.itemType.toLowerCase() === "episode" &&
            item.seasonNumber != null &&
            item.episodeNumber != null
        ) {
            const tag = `S${String(item.seasonNumber).padStart(2, "0")}E${String(item.episodeNumber).padStart(2, "0")}`;
            return item.showTitle
                ? `${item.showTitle} · ${tag} · ${item.title}`
                : `${tag} · ${item.title}`;
        }
        return item.title;
    }

    function formatEta(remainingBytes: number, mbps: number | null | undefined): string | null {
        if (!mbps || mbps <= 0 || remainingBytes <= 0) return null;
        const bytesPerSec = (mbps * 1_000_000) / 8;
        const secs = Math.round(remainingBytes / bytesPerSec);
        if (!Number.isFinite(secs) || secs <= 0) return null;
        if (secs < 60) return `~${secs}s left`;
        const mins = Math.floor(secs / 60);
        const rem = secs % 60;
        if (mins < 60) return rem > 0 ? `~${mins}m ${rem}s left` : `~${mins}m left`;
        const hrs = Math.floor(mins / 60);
        const remMins = mins % 60;
        return `~${hrs}h ${remMins}m left`;
    }

    async function loadConcurrency() {
        if (!canManageSettings) return;
        try {
            const summary = await fetchPinnedStorageSummary();
            maxConcurrent = Math.max(1, Math.min(8, summary.maxConcurrentItems || 2));
        } catch {
            // Keep existing value on transient failure.
        }
    }

    async function loadQueue() {
        if (!canManageSettings) return;
        try {
            const next = await fetchPinQueue(100);
            const activeIds = new Set<number | string>();
            const nextSpeeds: Record<number, number | null> = {};
            let sampleTotalMbps = 0;
            for (const item of next) {
                if (item.pinState === "pinning") {
                    activeIds.add(item.entryId);
                    const s = speedTracker.observe(item.entryId, item.pinnedBytes);
                    nextSpeeds[item.entryId] = s;
                    if (s && s > 0) sampleTotalMbps += s;
                }
            }
            speedTracker.prune(activeIds);
            speeds = nextSpeeds;
            items = next;
            if (activeIds.size > 0 || bwHistory.length > 0) {
                bwHistory = [...bwHistory, sampleTotalMbps].slice(-MAX_BW_SAMPLES);
            }
        } catch {
            // Non-critical: keep previous snapshot on transient poll failure.
        } finally {
            loading = false;
        }
    }

    $effect(() => {
        if (!canManageSettings) return;
        void loadConcurrency();
    });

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

    async function adjustConcurrency(delta: number) {
        const next = Math.max(1, Math.min(8, maxConcurrent + delta));
        if (next === maxConcurrent || updatingConcurrency) return;
        updatingConcurrency = true;
        try {
            maxConcurrent = await setPinConcurrency(next);
            toast.success(`Simultaneous pin downloads set to ${maxConcurrent}`);
            await loadQueue();
            await onChanged?.();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Failed to update concurrency");
        } finally {
            updatingConcurrency = false;
        }
    }

    async function applyReorder(nextOrder: PinQueueItem[]) {
        if (reordering) return;
        reordering = true;
        const ids = nextOrder.map((i) => i.entryId);
        // Optimistic reorder in UI
        items = [...nextOrder, ...failedItems];
        try {
            await reorderPinQueue(ids);
            await loadQueue();
            await onChanged?.();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Failed to reorder pin queue");
            await loadQueue();
        } finally {
            reordering = false;
        }
    }

    function moveIndex(fromIdx: number, toIdx: number) {
        if (fromIdx === toIdx || fromIdx < 0 || toIdx < 0 || toIdx >= queueItems.length) return;
        const next = [...queueItems];
        const [moved] = next.splice(fromIdx, 1);
        next.splice(toIdx, 0, moved);
        void applyReorder(next);
    }

    function handleDropOn(targetEntryId: number) {
        if (draggingEntryId == null || draggingEntryId === targetEntryId) {
            draggingEntryId = null;
            dragOverEntryId = null;
            return;
        }
        const fromIdx = queueItems.findIndex((i) => i.entryId === draggingEntryId);
        const toIdx = queueItems.findIndex((i) => i.entryId === targetEntryId);
        draggingEntryId = null;
        dragOverEntryId = null;
        if (fromIdx !== -1 && toIdx !== -1) {
            moveIndex(fromIdx, toIdx);
        }
    }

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
            ? "space-y-4"
            : "border-border bg-card/50 space-y-4 rounded-xl border p-4"}>
        <!-- Header (clean 2-row stack on mobile, single row on desktop; pr-9 in modal mode) -->
        <div
            class="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between {compact
                ? 'pr-9'
                : ''}">
            <div class="flex flex-wrap items-center gap-2">
                <HardDrive class="text-primary h-4 w-4 shrink-0" />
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

            <div class="flex items-center justify-between gap-2 sm:justify-end">
                <!-- Live simultaneous downloads stepper (1-8) -->
                <div
                    class="border-border bg-background/60 flex items-center gap-1 rounded-lg border px-2 py-0.5 text-xs">
                    <span class="text-muted-foreground mr-1">Simultaneous:</span>
                    <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        disabled={updatingConcurrency || maxConcurrent <= 1}
                        aria-label="Decrease simultaneous pin downloads"
                        onclick={() => adjustConcurrency(-1)}
                        class="h-6 w-6">
                        <Minus class="h-3 w-3" />
                    </Button>
                    <span class="text-primary min-w-5 text-center font-mono font-semibold">
                        {maxConcurrent}
                    </span>
                    <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        disabled={updatingConcurrency || maxConcurrent >= 8}
                        aria-label="Increase simultaneous pin downloads"
                        onclick={() => adjustConcurrency(1)}
                        class="h-6 w-6">
                        <Plus class="h-3 w-3" />
                    </Button>
                </div>

                <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onclick={() => void loadQueue()}
                    class="text-muted-foreground hover:text-foreground h-7 gap-1.5 px-2.5 text-xs">
                    <RefreshCw class="h-3 w-3" />
                    Refresh
                </Button>
            </div>
        </div>

        <!-- Live Bandwidth Graph (Mbps) -->
        {#if pinningCount > 0 || bwHistory.some((v) => v > 0)}
            <div class="border-border bg-background/60 space-y-2 rounded-xl border p-3">
                <div class="flex flex-wrap items-baseline justify-between gap-2">
                    <div class="flex flex-wrap items-baseline gap-2.5">
                        <span
                            class="text-muted-foreground text-[10px] font-semibold tracking-wider uppercase">
                            Live Pin Bandwidth
                        </span>
                        <span class="text-primary font-mono text-lg font-bold">
                            {formatPinSpeedMbps(totalMbps) ?? "0 Mbps"}
                        </span>
                        <span class="text-muted-foreground font-mono text-xs">
                            Peak {formatPinSpeedMbps(peakMbps) ?? "0 Mbps"} · {pinningCount} active
                        </span>
                    </div>
                    <span class="text-muted-foreground font-mono text-[10px]">
                        Max {chartScaleMax} Mbps
                    </span>
                </div>
                <svg
                    viewBox="0 0 {CHART_W} {CHART_H}"
                    class="h-20 w-full overflow-visible"
                    preserveAspectRatio="none"
                    aria-label="Live pin bandwidth chart in Mbps">
                    <line
                        x1="0"
                        y1={CHART_H * 0.5}
                        x2={CHART_W}
                        y2={CHART_H * 0.5}
                        stroke="var(--border)"
                        stroke-dasharray="4 4" />
                    <line
                        x1="0"
                        y1={CHART_H - 1}
                        x2={CHART_W}
                        y2={CHART_H - 1}
                        stroke="var(--border)" />
                    <path d={chartPaths.area} fill="var(--primary)" fill-opacity="0.16" />
                    <path
                        d={chartPaths.line}
                        fill="none"
                        stroke="var(--primary)"
                        stroke-width="2"
                        stroke-linejoin="round"
                        stroke-linecap="round" />
                    {#if chartPaths.last}
                        <circle
                            cx={chartPaths.last.x}
                            cy={chartPaths.last.y}
                            r="3.5"
                            fill="var(--primary)" />
                    {/if}
                </svg>
            </div>
        {/if}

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
            {#if queueItems.length > 0}
                <div class="space-y-2">
                    <p
                        class="text-muted-foreground text-[11px] font-semibold tracking-wider uppercase">
                        Queue Order (Top {maxConcurrent} run simultaneously — drag or use arrows to
                        reorder)
                    </p>
                    <ol class="space-y-2">
                        {#each queueItems as item, idx (item.entryId)}
                            {#if idx === maxConcurrent}
                                <li class="flex items-center gap-2 py-0.5">
                                    <div class="border-border flex-1 border-t border-dashed"></div>
                                    <span
                                        class="text-muted-foreground text-[10px] font-semibold tracking-wider uppercase">
                                        Active Limit ({maxConcurrent}) — promoting above pauses
                                        &amp; resumes
                                    </span>
                                    <div class="border-border flex-1 border-t border-dashed"></div>
                                </li>
                            {/if}

                            {@const isBusy = busyIds.has(item.entryId)}
                            {@const isPinning = item.pinState === "pinning"}
                            {@const pct =
                                item.fileSize > 0
                                    ? Math.min(
                                          99,
                                          Math.round((item.pinnedBytes / item.fileSize) * 100)
                                      )
                                    : 0}
                            {@const speedMbps = speeds[item.entryId]}
                            {@const speedLabel = formatPinSpeedMbps(speedMbps)}
                            {@const eta = isPinning
                                ? formatEta(item.fileSize - item.pinnedBytes, speedMbps)
                                : null}
                            {@const sources = formatLibrarySourceProviders(item.provider)}
                            <li
                                draggable={queueItems.length > 1}
                                ondragstart={() => (draggingEntryId = item.entryId)}
                                ondragover={(e) => {
                                    e.preventDefault();
                                    dragOverEntryId = item.entryId;
                                }}
                                ondragleave={() => {
                                    if (dragOverEntryId === item.entryId) dragOverEntryId = null;
                                }}
                                ondrop={(e) => {
                                    e.preventDefault();
                                    handleDropOn(item.entryId);
                                }}
                                ondragend={() => {
                                    draggingEntryId = null;
                                    dragOverEntryId = null;
                                }}
                                class="space-y-2 rounded-lg border p-3 transition-colors {dragOverEntryId ===
                                item.entryId
                                    ? 'border-primary bg-primary/10'
                                    : isPinning
                                      ? 'border-primary/40 bg-card'
                                      : 'border-border bg-card/60'}">
                                <div class="flex items-start justify-between gap-2">
                                    <div class="flex min-w-0 flex-1 items-center gap-2">
                                        {#if queueItems.length > 1}
                                            <GripVertical
                                                class="text-muted-foreground/70 hidden h-4 w-4 shrink-0 cursor-grab active:cursor-grabbing sm:block" />
                                        {/if}
                                        <span
                                            class="font-mono text-xs font-semibold {isPinning
                                                ? 'text-primary'
                                                : 'text-muted-foreground'}">
                                            #{idx + 1}
                                        </span>
                                        <span class="truncate text-sm font-medium">
                                            {formatItemTitle(item)}
                                        </span>
                                        {#each sources as src (src)}
                                            <Badge
                                                variant="outline"
                                                class="hidden font-mono text-[10px] sm:inline-flex">
                                                {src}
                                            </Badge>
                                        {/each}
                                    </div>

                                    <Button
                                        type="button"
                                        variant="ghost"
                                        size="icon"
                                        disabled={isBusy}
                                        aria-label="Cancel pin for {item.title}"
                                        title="Cancel / remove from queue"
                                        onclick={() => handleCancel(item.entryId)}
                                        class="text-muted-foreground hover:text-destructive -mt-0.5 -mr-1 h-7 w-7 shrink-0">
                                        {#if isBusy}
                                            <Loader2 class="h-3.5 w-3.5 animate-spin" />
                                        {:else}
                                            <X class="h-3.5 w-3.5" />
                                        {/if}
                                    </Button>
                                </div>

                                <div class="flex flex-wrap items-center justify-between gap-2">
                                    <div class="flex flex-wrap items-center gap-1.5">
                                        {#if isPinning}
                                            <Badge
                                                variant="secondary"
                                                class="border-primary/40 bg-primary/15 text-primary gap-1 border font-mono text-xs">
                                                <Loader2 class="h-3 w-3 animate-spin" />
                                                {pct}%{#if speedLabel}
                                                    · {speedLabel}{/if}
                                            </Badge>
                                        {:else}
                                            <Badge
                                                variant="outline"
                                                class="text-muted-foreground gap-1 font-mono text-xs">
                                                <Clock class="h-3 w-3" />
                                                {item.pinnedBytes > 0
                                                    ? `Paused ${pct}%`
                                                    : "Queued"} · {formatBytes(item.fileSize)}
                                            </Badge>
                                        {/if}
                                        {#each sources as src (src)}
                                            <Badge
                                                variant="outline"
                                                class="font-mono text-[10px] sm:hidden">
                                                {src}
                                            </Badge>
                                        {/each}
                                    </div>

                                    {#if queueItems.length > 1}
                                        <div
                                            class="border-border bg-background/60 inline-flex shrink-0 items-center divide-x rounded-md border">
                                            <button
                                                type="button"
                                                disabled={reordering || idx === 0}
                                                title="Move to top"
                                                aria-label="Move {item.title} to top"
                                                onclick={() => moveIndex(idx, 0)}
                                                class="text-muted-foreground hover:bg-muted hover:text-foreground inline-flex h-7 w-7 items-center justify-center transition-colors disabled:opacity-35">
                                                <ArrowUpToLine class="h-3.5 w-3.5" />
                                            </button>
                                            <button
                                                type="button"
                                                disabled={reordering || idx === 0}
                                                title="Move up"
                                                aria-label="Move {item.title} up"
                                                onclick={() => moveIndex(idx, idx - 1)}
                                                class="text-muted-foreground hover:bg-muted hover:text-foreground inline-flex h-7 w-7 items-center justify-center transition-colors disabled:opacity-35">
                                                <ArrowUp class="h-3.5 w-3.5" />
                                            </button>
                                            <button
                                                type="button"
                                                disabled={reordering ||
                                                    idx === queueItems.length - 1}
                                                title="Move down"
                                                aria-label="Move {item.title} down"
                                                onclick={() => moveIndex(idx, idx + 1)}
                                                class="text-muted-foreground hover:bg-muted hover:text-foreground inline-flex h-7 w-7 items-center justify-center transition-colors disabled:opacity-35">
                                                <ArrowDown class="h-3.5 w-3.5" />
                                            </button>
                                        </div>
                                    {/if}
                                </div>

                                {#if isPinning || item.pinnedBytes > 0}
                                    <div class="space-y-1">
                                        <div
                                            class="bg-muted h-1.5 w-full overflow-hidden rounded-full">
                                            <div
                                                class="h-full transition-all duration-300 {isPinning
                                                    ? 'bg-primary'
                                                    : 'bg-muted-foreground/50'}"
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
                                                {pct}%{#if speedLabel}
                                                    · {speedLabel}{/if}{#if eta}
                                                    · {eta}{/if}
                                            </span>
                                        </div>
                                    </div>
                                {/if}
                            </li>
                        {/each}
                    </ol>
                </div>
            {/if}

            {#if failedItems.length > 0}
                <div class="space-y-2 pt-1">
                    <p
                        class="text-destructive/80 text-[11px] font-semibold tracking-wider uppercase">
                        Failed ({failedItems.length})
                    </p>
                    <div class="space-y-2">
                        {#each failedItems as item (item.entryId)}
                            {@const isBusy = busyIds.has(item.entryId)}
                            {@const errInfo = summarizePinError(item.pinError)}
                            {@const isExpanded = expandedErrorIds.has(item.entryId)}
                            <div
                                class="border-destructive/30 bg-destructive/5 space-y-2 rounded-lg border p-3">
                                <div class="flex flex-wrap items-center justify-between gap-2">
                                    <div class="min-w-0 flex-1">
                                        <span class="truncate text-sm font-medium">
                                            {formatItemTitle(item)}
                                        </span>
                                        <div class="mt-0.5 flex flex-wrap items-center gap-2">
                                            <span class="text-destructive text-xs">
                                                {errInfo.summary}
                                            </span>
                                            {#if errInfo.detail}
                                                <button
                                                    type="button"
                                                    onclick={() => toggleErrorDetail(item.entryId)}
                                                    aria-expanded={isExpanded}
                                                    class="text-muted-foreground hover:text-foreground inline-flex items-center gap-0.5 text-[11px] font-medium transition-colors">
                                                    {#if isExpanded}
                                                        <ChevronDown class="h-3 w-3" />
                                                    {:else}
                                                        <ChevronRight class="h-3 w-3" />
                                                    {/if}
                                                    Details
                                                </button>
                                            {/if}
                                        </div>
                                    </div>
                                    <div class="flex shrink-0 items-center gap-1.5">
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
                                        <Button
                                            type="button"
                                            variant="ghost"
                                            size="icon"
                                            disabled={isBusy}
                                            aria-label="Dismiss failed pin for {item.title}"
                                            title="Dismiss"
                                            onclick={() => handleCancel(item.entryId)}
                                            class="text-muted-foreground hover:text-destructive h-7 w-7">
                                            <X class="h-3.5 w-3.5" />
                                        </Button>
                                    </div>
                                </div>
                                {#if isExpanded && errInfo.detail}
                                    <pre
                                        class="bg-background/80 border-destructive/20 text-muted-foreground overflow-x-auto rounded-md border px-2.5 py-2 font-mono text-[11px] whitespace-pre-wrap break-all">{errInfo.detail}</pre>
                                {/if}
                            </div>
                        {/each}
                    </div>
                </div>
            {/if}
        {/if}
    </section>
{/if}
