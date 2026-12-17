<script lang="ts">
    import { onMount } from "svelte";
    import { toast } from "svelte-sonner";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import { Slider } from "#lib/components/ui/slider/index.js";
    import { formatBytes } from "#lib/helpers.js";
    import {
        fetchPinDirDiskSpace,
        fetchPinnedStorageSummary,
        migratePinDir,
        type PinDirDiskSpace,
        type PinDirMigrationAction,
        type PinnedStorageSummary
    } from "#lib/services/pin.js";
    import AlertTriangle from "@lucide/svelte/icons/alert-triangle";
    import FolderSync from "@lucide/svelte/icons/folder-sync";
    import HardDrive from "@lucide/svelte/icons/hard-drive";
    import Loader2 from "@lucide/svelte/icons/loader-2";
    import Trash2 from "@lucide/svelte/icons/trash-2";

    const GIB = 1024 * 1024 * 1024;

    let {
        filesystem = $bindable()
    }: {
        filesystem: Record<string, unknown>;
    } = $props();

    let summary = $state<PinnedStorageSummary | null>(null);
    let candidateDisk = $state<PinDirDiskSpace | null>(null);
    let loading = $state(true);
    let migrating = $state(false);
    let migrateDialogOpen = $state(false);

    const configuredDir = $derived(
        typeof filesystem?.pin_dir === "string" ? filesystem.pin_dir.trim() : "/riven-pinned"
    );
    const minFreeGb = $derived(
        typeof filesystem?.pin_min_free_gb === "number" ? Math.max(0, filesystem.pin_min_free_gb) : 50
    );
    const maxPinGb = $derived(
        typeof filesystem?.pin_max_gb === "number" ? Math.max(0, filesystem.pin_max_gb) : 200
    );

    const dirChangedWithFiles = $derived(
        summary != null &&
            summary.fileCount > 0 &&
            configuredDir.length > 0 &&
            configuredDir.replace(/\/+$/, "") !== summary.pinDir.replace(/\/+$/, "")
    );

    const activeDiskTotal = $derived(
        candidateDisk?.diskTotalBytes ?? summary?.diskTotalBytes ?? 0
    );
    const activeDiskFree = $derived(
        candidateDisk?.diskFreeBytes ?? summary?.diskFreeBytes ?? 0
    );

    const sliderMaxGb = $derived.by(() => {
        if (activeDiskTotal <= 0) return 1000;
        const totalGb = Math.floor(activeDiskTotal / GIB);
        const usable = Math.max(10, totalGb - minFreeGb);
        return Math.max(usable, maxPinGb);
    });

    const otherUsedBytes = $derived.by(() => {
        if (activeDiskTotal <= 0) return 0;
        const usedTotal = Math.max(0, activeDiskTotal - activeDiskFree);
        const pinnedOnThisDisk = candidateDisk ? 0 : (summary?.pinnedBytes ?? 0);
        return Math.max(0, usedTotal - pinnedOnThisDisk);
    });

    const pinnedBytesDisplay = $derived(summary?.pinnedBytes ?? 0);
    const allocatedExtraBytes = $derived(
        Math.max(0, maxPinGb * GIB - pinnedBytesDisplay)
    );

    const pct = (bytes: number) =>
        activeDiskTotal > 0 ? Math.min(100, Math.max(0, (bytes / activeDiskTotal) * 100)) : 0;

    async function refreshSummary() {
        loading = true;
        try {
            summary = await fetchPinnedStorageSummary();
        } catch {
            summary = null;
        } finally {
            loading = false;
        }
    }

    async function probeCandidateDisk() {
        if (!configuredDir?.startsWith("/")) return;
        try {
            candidateDisk = await fetchPinDirDiskSpace(configuredDir);
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Could not inspect path");
        }
    }

    async function runMigration(action: PinDirMigrationAction) {
        migrating = true;
        try {
            const res = await migratePinDir(configuredDir, action);
            if (action === "MOVE") {
                toast.success(
                    `Moved ${res.movedCount} pinned ${res.movedCount === 1 ? "file" : "files"} to ${res.newDir}`
                );
            } else {
                toast.success(
                    `Removed ${res.removedCount} pinned ${res.removedCount === 1 ? "file" : "files"} and switched to ${res.newDir}`
                );
            }
            filesystem.pin_dir = res.newDir;
            candidateDisk = null;
            migrateDialogOpen = false;
            await refreshSummary();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Failed to migrate pinned directory");
        } finally {
            migrating = false;
        }
    }

    onMount(() => {
        void refreshSummary();
    });
</script>

<div class="border-border bg-card/60 space-y-4 rounded-xl border p-4">
    <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
            <HardDrive class="text-primary h-4 w-4" />
            <div>
                <h3 class="text-sm font-semibold">Pinned Media Storage Budget</h3>
                <p class="text-muted-foreground text-xs">
                    Disk metrics for <code class="text-foreground">{configuredDir || "/riven-pinned"}</code>
                    {#if summary}
                        · {summary.fileCount} pinned {summary.fileCount === 1 ? "file" : "files"}
                    {/if}
                </p>
            </div>
        </div>
        {#if summary && configuredDir.replace(/\/+$/, "") !== summary.pinDir.replace(/\/+$/, "")}
            <Button type="button" variant="outline" size="sm" onclick={probeCandidateDisk}>
                Check path disk space
            </Button>
        {/if}
    </div>

    {#if loading && !summary}
        <div class="text-muted-foreground flex items-center gap-2 text-xs">
            <Loader2 class="h-3.5 w-3.5 animate-spin" />
            Reading disk capacity…
        </div>
    {:else if activeDiskTotal > 0}
        <!-- Stacked capacity bar -->
        <div class="space-y-2">
            <div class="bg-muted flex h-3 w-full overflow-hidden rounded-full">
                <div
                    class="bg-muted-foreground/40 h-full transition-all"
                    style="width: {pct(otherUsedBytes)}%"
                    title="Other files on disk: {formatBytes(otherUsedBytes)}">
                </div>
                <div
                    class="bg-primary h-full transition-all"
                    style="width: {pct(pinnedBytesDisplay)}%"
                    title="Currently pinned: {formatBytes(pinnedBytesDisplay)}">
                </div>
                <div
                    class="bg-primary/35 h-full transition-all"
                    style="width: {pct(allocatedExtraBytes)}%"
                    title="Remaining pin budget: {formatBytes(allocatedExtraBytes)}">
                </div>
            </div>
            <div class="text-muted-foreground flex flex-wrap gap-x-4 gap-y-1 text-xs">
                <span class="flex items-center gap-1.5">
                    <span class="bg-muted-foreground/40 inline-block h-2 w-2 rounded-full"></span>
                    Other: {formatBytes(otherUsedBytes)}
                </span>
                <span class="flex items-center gap-1.5">
                    <span class="bg-primary inline-block h-2 w-2 rounded-full"></span>
                    Pinned: {formatBytes(pinnedBytesDisplay)}
                </span>
                <span class="flex items-center gap-1.5">
                    <span class="bg-primary/35 inline-block h-2 w-2 rounded-full"></span>
                    Budget: {maxPinGb} GB
                </span>
                <span class="ml-auto">
                    Free: <strong class="text-foreground">{formatBytes(activeDiskFree)}</strong>
                    / {formatBytes(activeDiskTotal)}
                </span>
            </div>
        </div>

        <!-- Budget slider synced with filesystem.pin_max_gb -->
        <div class="space-y-2 pt-1">
            <div class="flex items-center justify-between text-xs">
                <span class="font-medium">Max Pinned Storage Budget</span>
                <span class="text-primary font-semibold">{maxPinGb} GB</span>
            </div>
            <Slider
                type="single"
                value={maxPinGb}
                min={0}
                max={sliderMaxGb}
                step={10}
                onValueChange={(v: number) => {
                    filesystem.pin_max_gb = v;
                }} />
            <div class="text-muted-foreground flex justify-between text-[11px]">
                <span>0 GB</span>
                <span>Safety reserve: {minFreeGb} GB min free</span>
                <span>{sliderMaxGb} GB</span>
            </div>
        </div>
    {/if}

    {#if dirChangedWithFiles && summary}
        <div
            class="border-primary/40 bg-primary/10 flex flex-wrap items-center justify-between gap-3 rounded-lg border px-3 py-2.5">
            <div class="flex items-start gap-2 text-xs">
                <AlertTriangle class="text-primary mt-0.5 h-4 w-4 shrink-0" />
                <div>
                    <p class="font-medium">
                        You have {summary.fileCount} pinned {summary.fileCount === 1
                            ? "file"
                            : "files"} ({formatBytes(summary.pinnedBytes)}) in
                        <code>{summary.pinDir}</code>.
                    </p>
                    <p class="text-muted-foreground mt-0.5">
                        Choose whether to move them to <code>{configuredDir}</code> or unpin and
                        delete the local copies before switching.
                    </p>
                </div>
            </div>
            <Button
                type="button"
                size="sm"
                onclick={() => (migrateDialogOpen = true)}
                class="gap-1.5">
                <FolderSync class="h-3.5 w-3.5" />
                Apply Path Change…
            </Button>
        </div>

        <Dialog.Root bind:open={migrateDialogOpen}>
            <Dialog.Content class="max-w-md">
                <Dialog.Header>
                    <Dialog.Title>Change Pinned Storage Directory</Dialog.Title>
                    <Dialog.Description>
                        Moving from <code>{summary.pinDir}</code> to <code>{configuredDir}</code>
                        affects {summary.fileCount} pinned {summary.fileCount === 1
                            ? "file"
                            : "files"} ({formatBytes(summary.pinnedBytes)}).
                    </Dialog.Description>
                </Dialog.Header>
                <div class="space-y-2.5 py-2">
                    <Button
                        type="button"
                        disabled={migrating}
                        onclick={() => runMigration("MOVE")}
                        class="w-full justify-start gap-2">
                        {#if migrating}
                            <Loader2 class="h-4 w-4 animate-spin" />
                        {:else}
                            <FolderSync class="h-4 w-4" />
                        {/if}
                        Move existing pinned files to new path
                    </Button>
                    <Button
                        type="button"
                        variant="destructive"
                        disabled={migrating}
                        onclick={() => runMigration("DELETE_AND_UNPIN")}
                        class="w-full justify-start gap-2">
                        {#if migrating}
                            <Loader2 class="h-4 w-4 animate-spin" />
                        {:else}
                            <Trash2 class="h-4 w-4" />
                        {/if}
                        Unpin &amp; delete local copies (fall back to virtual)
                    </Button>
                </div>
                <Dialog.Footer>
                    <Button
                        type="button"
                        variant="ghost"
                        disabled={migrating}
                        onclick={() => (migrateDialogOpen = false)}>
                        Cancel
                    </Button>
                </Dialog.Footer>
            </Dialog.Content>
        </Dialog.Root>
    {/if}
</div>
