<script lang="ts">
    import { page } from "$app/state";
    import { toast } from "svelte-sonner";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import { can } from "#lib/permissions.js";
    import { formatBytes } from "#lib/helpers.js";
    import { formatPinSpeedMbps, PinSpeedTracker } from "#lib/utils/pin-speed.js";
    import {
        getFilesystemEntryLabel,
        type GqlFilesystemEntry,
        type RivenMediaItem
    } from "#lib/services/riven-media.js";
    import {
        fetchPinnedStorageSummary,
        pinFilesystemEntries,
        pinMediaItems,
        unpinFilesystemEntries,
        type PinnedStorageSummary
    } from "#lib/services/pin.js";
    import HardDrive from "@lucide/svelte/icons/hard-drive";
    import Loader2 from "@lucide/svelte/icons/loader-2";
    import Pin from "@lucide/svelte/icons/pin";
    import PinOff from "@lucide/svelte/icons/pin-off";

    let {
        riven,
        title,
        isTv = false,
        onChanged
    }: {
        riven: RivenMediaItem | null;
        title: string;
        isTv?: boolean;
        onChanged: () => Promise<void> | void;
    } = $props();

    const canManageSettings = $derived(can(page.data.permissions, "MANAGE_SETTINGS"));

    const allEntries = $derived.by((): GqlFilesystemEntry[] => {
        if (!riven) return [];
        if (!isTv) {
            if (riven.filesystemEntries && riven.filesystemEntries.length > 0) {
                return riven.filesystemEntries;
            }
            return riven.filesystemEntry ? [riven.filesystemEntry] : [];
        }
        const entries: GqlFilesystemEntry[] = [];
        for (const season of riven.seasons ?? []) {
            for (const ep of season.episodes ?? []) {
                if (ep.filesystemEntries && ep.filesystemEntries.length > 0) {
                    entries.push(...ep.filesystemEntries);
                } else if (ep.filesystemEntry) {
                    entries.push(ep.filesystemEntry);
                }
            }
        }
        return entries;
    });

    const pinnedEntries = $derived(allEntries.filter((e) => e.pinState === "pinned"));
    const activeEntries = $derived(
        allEntries.filter((e) => e.pinState === "queued" || e.pinState === "pinning")
    );
    const failedEntries = $derived(allEntries.filter((e) => e.pinState === "failed"));

    const aggregateState = $derived.by((): "unpinned" | "pinning" | "partial" | "pinned" => {
        if (activeEntries.length > 0) return "pinning";
        if (allEntries.length > 0 && pinnedEntries.length === allEntries.length) return "pinned";
        if (pinnedEntries.length > 0) return "partial";
        return "unpinned";
    });

    const activeProgress = $derived.by(() => {
        let total = 0;
        let done = 0;
        for (const e of activeEntries) {
            total += Math.max(e.fileSize, 0);
            done += Math.max(e.pinnedBytes ?? 0, 0);
        }
        const pct = total > 0 ? Math.min(99, Math.round((done / total) * 100)) : 0;
        return { done, total, pct };
    });
    const activeProgressPct = $derived(activeProgress.pct);

    // Distinct ranking profiles available for TV shows with multiple qualities
    const availableProfiles = $derived.by(() => {
        const map = new Map<string, { name: string; count: number; totalBytes: number }>();
        for (const e of allEntries) {
            const key = e.rankingProfileName?.trim() || "Default";
            const cur = map.get(key) ?? { name: key, count: 0, totalBytes: 0 };
            cur.count += 1;
            cur.totalBytes += Math.max(e.fileSize, 0);
            map.set(key, cur);
        }
        return Array.from(map.values());
    });

    let dialogOpen = $state(false);
    let busy = $state(false);
    let storageSummary = $state<PinnedStorageSummary | null>(null);
    let selectedEntryId = $state<number | null>(null);
    let selectedProfile = $state<string>("__ALL__");
    const speedTracker = new PinSpeedTracker();
    let liveSpeedMbps = $state<number | null>(null);
    const liveSpeedLabel = $derived(formatPinSpeedMbps(liveSpeedMbps));

    $effect(() => {
        if (activeEntries.length === 0) {
            speedTracker.clear();
            liveSpeedMbps = null;
            return;
        }
        const key = riven?.id ?? "pin";
        liveSpeedMbps = speedTracker.observe(key, activeProgress.done);
    });

    // Live poll while any entry for this item is actively pinning/queued
    $effect(() => {
        if (!canManageSettings || activeEntries.length === 0) return;
        const timer = setInterval(() => {
            void onChanged();
        }, 3500);
        return () => clearInterval(timer);
    });

    async function loadSummary() {
        try {
            storageSummary = await fetchPinnedStorageSummary();
        } catch {
            storageSummary = null;
        }
    }

    async function handleButtonClick() {
        if (busy || allEntries.length === 0) return;
        if (aggregateState === "unpinned" && !isTv && allEntries.length === 1) {
            // Single-version movie: pin directly without an extra dialog
            await doPinEntries([allEntries[0].id]);
            return;
        }
        selectedEntryId =
            allEntries.find((e) => e.pinState !== "pinned")?.id ?? allEntries[0]?.id ?? null;
        selectedProfile = availableProfiles.length === 1 ? availableProfiles[0].name : "__ALL__";
        dialogOpen = true;
        void loadSummary();
    }

    async function doPinEntries(ids: number[]) {
        if (ids.length === 0) return;
        busy = true;
        try {
            const res = await pinFilesystemEntries(ids);
            toast.success(
                res.affectedCount > 0
                    ? `Queued ${res.affectedCount} ${res.affectedCount === 1 ? "file" : "files"} to pin to local disk`
                    : "Already pinned or queued"
            );
            dialogOpen = false;
            await onChanged();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Failed to pin media");
        } finally {
            busy = false;
        }
    }

    async function doPinShow() {
        if (!riven?.id) return;
        busy = true;
        try {
            const profileArg =
                selectedProfile === "__ALL__" || selectedProfile === "Default"
                    ? null
                    : selectedProfile;
            const res = await pinMediaItems([riven.id], profileArg);
            toast.success(
                res.affectedCount > 0
                    ? `Queued ${res.affectedCount} ${res.affectedCount === 1 ? "file" : "files"} to pin to local disk`
                    : "All matching files are already pinned or queued"
            );
            dialogOpen = false;
            await onChanged();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Failed to pin media");
        } finally {
            busy = false;
        }
    }

    async function doUnpinEntries(ids: number[]) {
        if (ids.length === 0) return;
        busy = true;
        try {
            const res = await unpinFilesystemEntries(ids);
            toast.success(
                `Unpinned ${res.affectedCount} ${res.affectedCount === 1 ? "file" : "files"} — returned to virtual streaming`
            );
            dialogOpen = false;
            await onChanged();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Failed to unpin media");
        } finally {
            busy = false;
        }
    }

    function formatEntryCodec(entry: GqlFilesystemEntry): string {
        const parts: string[] = [];
        const v = entry.mediaMetadata?.video;
        if (v?.codec) parts.push(v.codec.toUpperCase());
        if (v?.hdrType) parts.push(v.hdrType);
        const a = entry.mediaMetadata?.audioTracks?.[0];
        if (a?.codec) parts.push(a.codec.toUpperCase());
        return parts.join(" · ");
    }

    const remainingBudgetBytes = $derived.by(() => {
        if (!storageSummary) return null;
        return Math.max(0, storageSummary.maxPinBytes - storageSummary.pinnedBytes);
    });
</script>

{#if canManageSettings && allEntries.length > 0}
    <Button
        variant="secondary"
        size="default"
        disabled={busy}
        onclick={handleButtonClick}
        class={aggregateState === "pinned"
            ? "border-primary/50 bg-primary/15 text-primary hover:bg-primary/25 gap-1.5 border px-4"
            : aggregateState === "pinning"
              ? "border-primary/50 text-primary hover:bg-primary/10 gap-1.5 border bg-transparent px-4"
              : "border-border text-muted-foreground hover:bg-muted hover:text-foreground gap-1.5 border bg-transparent px-4"}>
        {#if busy || aggregateState === "pinning"}
            <Loader2 class="h-3.5 w-3.5 animate-spin" />
            {#if aggregateState === "pinning"}
                Pinning {activeProgressPct}%{#if liveSpeedLabel}
                    · {liveSpeedLabel}{/if}
            {:else}
                Working…
            {/if}
        {:else if aggregateState === "pinned"}
            <Pin class="h-3.5 w-3.5 fill-current" />
            Pinned
        {:else if aggregateState === "partial"}
            <Pin class="h-3.5 w-3.5" />
            Pinned ({pinnedEntries.length}/{allEntries.length})
        {:else}
            <Pin class="h-3.5 w-3.5" />
            Pin to Disk
        {/if}
    </Button>

    <Dialog.Root bind:open={dialogOpen}>
        <Dialog.Content class="max-w-lg">
            <Dialog.Header>
                <Dialog.Title class="flex items-center gap-2">
                    <HardDrive class="text-primary h-4 w-4" />
                    Pin "{title}" to Local Disk
                </Dialog.Title>
                <Dialog.Description>
                    Pinned files are stored on local disk while staying transparently mounted in the
                    VFS, and are never replaced by automatic quality upgrades.
                </Dialog.Description>
            </Dialog.Header>

            <div class="space-y-4 py-2">
                {#if storageSummary}
                    <div
                        class="bg-muted/50 border-border flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 text-xs">
                        <span class="text-muted-foreground">
                            Pinned budget:
                            <strong class="text-foreground">
                                {formatBytes(storageSummary.pinnedBytes)}
                            </strong>
                            / {formatBytes(storageSummary.maxPinBytes)}
                        </span>
                        <span class="text-muted-foreground">
                            Remaining:
                            <strong class="text-primary">
                                {formatBytes(remainingBudgetBytes)}
                            </strong>
                        </span>
                    </div>
                {/if}

                {#if activeEntries.length > 0}
                    <div class="border-primary/30 bg-primary/5 space-y-1.5 rounded-lg border p-3">
                        <div class="flex items-center justify-between text-xs">
                            <span class="text-primary flex items-center gap-1.5 font-medium">
                                <Loader2 class="h-3.5 w-3.5 animate-spin" />
                                Downloading to local disk…
                            </span>
                            <span class="text-muted-foreground font-mono">
                                {formatBytes(activeProgress.done)} / {formatBytes(
                                    activeProgress.total
                                )} · {activeProgress.pct}%{#if liveSpeedLabel}
                                    · {liveSpeedLabel}{/if}
                            </span>
                        </div>
                        <div class="bg-muted h-2 w-full overflow-hidden rounded-full">
                            <div
                                class="bg-primary h-full transition-all duration-300"
                                style="width: {activeProgress.pct}%">
                            </div>
                        </div>
                    </div>
                {/if}

                {#if failedEntries.length > 0}
                    <div
                        class="border-destructive/40 bg-destructive/10 text-destructive rounded-lg border px-3 py-2 text-xs">
                        Last pin error: {failedEntries[0].pinError ?? "Unknown error"}
                    </div>
                {/if}

                {#if !isTv}
                    <div class="space-y-2">
                        <p class="text-muted-foreground text-xs font-medium uppercase">
                            Select quality version
                        </p>
                        {#each allEntries as entry, i (entry.id)}
                            {@const isSelected = selectedEntryId === entry.id}
                            {@const codec = formatEntryCodec(entry)}
                            <button
                                type="button"
                                onclick={() => (selectedEntryId = entry.id)}
                                class="flex w-full items-center justify-between gap-3 rounded-lg border px-3 py-2.5 text-left transition-colors {isSelected
                                    ? 'border-primary bg-primary/10'
                                    : 'border-border hover:bg-muted/50'}">
                                <div class="min-w-0">
                                    <div class="flex items-center gap-2">
                                        <span class="truncate text-sm font-medium">
                                            {getFilesystemEntryLabel(entry, `Version ${i + 1}`)}
                                        </span>
                                        {#if entry.pinState === "pinned"}
                                            <span
                                                class="bg-primary/15 text-primary rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase">
                                                Pinned
                                            </span>
                                        {:else if entry.pinState === "pinning" || entry.pinState === "queued"}
                                            <span
                                                class="bg-muted text-primary rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase">
                                                {entry.pinState}
                                            </span>
                                        {/if}
                                    </div>
                                    {#if codec}
                                        <p class="text-muted-foreground mt-0.5 text-xs">{codec}</p>
                                    {/if}
                                </div>
                                <span class="text-muted-foreground shrink-0 text-xs font-medium">
                                    {formatBytes(entry.fileSize)}
                                </span>
                            </button>
                        {/each}
                    </div>
                {:else}
                    <div class="space-y-2">
                        <p class="text-muted-foreground text-xs font-medium uppercase">
                            Show files ({allEntries.length} total · {pinnedEntries.length} pinned)
                        </p>
                        {#if availableProfiles.length > 1}
                            <div class="space-y-1.5">
                                <button
                                    type="button"
                                    onclick={() => (selectedProfile = "__ALL__")}
                                    class="flex w-full items-center justify-between rounded-lg border px-3 py-2 text-left text-sm {selectedProfile ===
                                    '__ALL__'
                                        ? 'border-primary bg-primary/10'
                                        : 'border-border hover:bg-muted/50'}">
                                    <span>All versions ({allEntries.length} files)</span>
                                    <span class="text-muted-foreground text-xs">
                                        {formatBytes(
                                            allEntries.reduce((s, e) => s + Math.max(e.fileSize, 0), 0)
                                        )}
                                    </span>
                                </button>
                                {#each availableProfiles as prof (prof.name)}
                                    <button
                                        type="button"
                                        onclick={() => (selectedProfile = prof.name)}
                                        class="flex w-full items-center justify-between rounded-lg border px-3 py-2 text-left text-sm {selectedProfile ===
                                        prof.name
                                            ? 'border-primary bg-primary/10'
                                            : 'border-border hover:bg-muted/50'}">
                                        <span>{prof.name} ({prof.count} files)</span>
                                        <span class="text-muted-foreground text-xs">
                                            {formatBytes(prof.totalBytes)}
                                        </span>
                                    </button>
                                {/each}
                            </div>
                        {:else}
                            <div
                                class="border-border flex items-center justify-between rounded-lg border px-3 py-2.5 text-sm">
                                <span>
                                    {allEntries.length} episode {allEntries.length === 1
                                        ? "file"
                                        : "files"}
                                </span>
                                <span class="text-muted-foreground text-xs font-medium">
                                    {formatBytes(
                                        allEntries.reduce((s, e) => s + Math.max(e.fileSize, 0), 0)
                                    )}
                                </span>
                            </div>
                        {/if}
                    </div>
                {/if}
            </div>

            <Dialog.Footer class="flex flex-wrap justify-between gap-2 sm:justify-between">
                <div class="flex gap-2">
                    {#if pinnedEntries.length > 0 || activeEntries.length > 0}
                        <Button
                            variant="destructive"
                            size="sm"
                            disabled={busy}
                            onclick={() =>
                                doUnpinEntries(
                                    [...pinnedEntries, ...activeEntries].map((e) => e.id)
                                )}
                            class="gap-1.5">
                            <PinOff class="h-3.5 w-3.5" />
                            {activeEntries.length > 0 && pinnedEntries.length === 0
                                ? "Cancel Pin"
                                : "Unpin All"}
                        </Button>
                    {/if}
                </div>
                <div class="flex gap-2">
                    <Button variant="ghost" size="sm" onclick={() => (dialogOpen = false)}>
                        Close
                    </Button>
                    {#if !isTv}
                        {@const chosen = allEntries.find((e) => e.id === selectedEntryId)}
                        {#if chosen && chosen.pinState !== "pinned" && chosen.pinState !== "pinning" && chosen.pinState !== "queued"}
                            <Button
                                size="sm"
                                disabled={busy}
                                onclick={() => doPinEntries([chosen.id])}
                                class="gap-1.5">
                                <Pin class="h-3.5 w-3.5" />
                                Pin Selected Version
                            </Button>
                        {:else if chosen && chosen.pinState === "pinned"}
                            <Button
                                variant="outline"
                                size="sm"
                                disabled={busy}
                                onclick={() => doUnpinEntries([chosen.id])}
                                class="gap-1.5">
                                <PinOff class="h-3.5 w-3.5" />
                                Unpin Selected
                            </Button>
                        {/if}
                    {:else if pinnedEntries.length < allEntries.length}
                        <Button size="sm" disabled={busy} onclick={doPinShow} class="gap-1.5">
                            <Pin class="h-3.5 w-3.5" />
                            {pinnedEntries.length > 0 ? "Pin Remaining" : "Pin to Disk"}
                        </Button>
                    {/if}
                </div>
            </Dialog.Footer>
        </Dialog.Content>
    </Dialog.Root>
{/if}
