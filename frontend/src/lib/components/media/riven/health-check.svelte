<script lang="ts">
    import { page } from "$app/state";
    import { toast } from "svelte-sonner";
    import { can } from "#lib/permissions.js";
    import { gqlClient } from "#lib/graphql-client.js";
    import { blacklistFilesystemEntry } from "#lib/services/library-mutations.js";
    import { cn } from "#lib/utils.js";
    import {
        healthKindLabel,
        healthStatusBadge,
        itemMayHaveFiles
    } from "#lib/utils/item-health.js";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button, type ButtonSize } from "#lib/components/ui/button/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import Hint from "#lib/components/hint.svelte";
    import HeartPulse from "@lucide/svelte/icons/heart-pulse";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import RefreshCw from "@lucide/svelte/icons/refresh-cw";
    import Ban from "@lucide/svelte/icons/ban";
    import type { ItemHealthReport } from "#lib/gql/schema.js";

    /**
     * Force-checks live health of all downloaded media files under one riven
     * item (Usenet NNTP segment/header verification and Debrid stream link
     * probing/refresh). Renders nothing when the caller lacks `SCRAPE_ITEMS`
     * or the item has no downloadable files yet.
     */
    interface Props {
        /** The riven media item id (not a TMDB/TVDB id). */
        itemId: number | string | null | undefined;
        /** Shown in the dialog title; display only. */
        title: string | null | undefined;
        /** Item state used to gate visibility unless `fileCount > 0` or `alwaysShow`. */
        itemState?: string | null;
        /** Explicit downloaded file count when known. */
        fileCount?: number | null;
        /** Skip state/file-count visibility filter (useful when launched from another dialog). */
        alwaysShow?: boolean;
        /** Button text; omit for an icon-only button. */
        label?: string;
        size?: ButtonSize;
        class?: string;
        open?: boolean;
        hideTrigger?: boolean;
        /** Invoked after a broken entry is blacklisted/replaced. */
        onChanged?: () => void | Promise<void>;
    }

    let {
        itemId,
        title,
        itemState,
        fileCount,
        alwaysShow = false,
        label,
        size = "sm",
        class: className = "",
        open = $bindable(false),
        hideTrigger = false,
        onChanged
    }: Props = $props();

    const MUTATION = `
        mutation CheckItemHealth($id: Int!) {
            checkItemHealth(mediaItemId: $id) {
                mediaItemId
                overallStatus
                totalFiles
                checkedFiles
                healthyCount
                refreshedCount
                unhealthyCount
                unknownCount
                truncated
                files {
                    entryId
                    mediaItemId
                    filename
                    itemLabel
                    provider
                    kind
                    status
                    detail
                    totalSegments
                    sampledSegments
                    missingSegments
                    missingPct
                    httpStatus
                    streamRefreshed
                }
            }
        }
    `;

    let loading = $state(false);
    let error = $state<string | null>(null);
    let report = $state<ItemHealthReport | null>(null);
    let lastCheckedItemId = $state<number | null>(null);
    let entryAction = $state<Record<number, "working" | "done">>({});

    const canCheck = $derived(can(page.data.permissions, "SCRAPE_ITEMS"));
    const canDelete = $derived(can(page.data.permissions, "DELETE_ITEMS"));
    const visible = $derived(
        itemId != null &&
            canCheck &&
            (alwaysShow || itemMayHaveFiles(itemState, fileCount))
    );

    async function runCheck() {
        const numericId = Number(itemId);
        if (!Number.isFinite(numericId) || loading) return;
        loading = true;
        error = null;
        try {
            const data = await gqlClient<{ checkItemHealth: ItemHealthReport }>(MUTATION, {
                id: numericId
            });
            report = data.checkItemHealth;
            lastCheckedItemId = numericId;
            entryAction = {};
        } catch (e) {
            error = e instanceof Error ? e.message : "Health check failed";
        } finally {
            loading = false;
        }
    }

    $effect(() => {
        if (!open || itemId == null) return;
        const numericId = Number(itemId);
        if (lastCheckedItemId !== numericId) {
            report = null;
            void runCheck();
        }
    });

    async function blacklistEntry(entryId: number, displayName: string) {
        if (entryAction[entryId] === "working" || entryAction[entryId] === "done") return;
        if (
            !confirm(
                `Blacklist "${displayName}"? This permanently excludes this release, removes the broken file entry, and queues a replacement search.`
            )
        ) {
            return;
        }
        entryAction = { ...entryAction, [entryId]: "working" };
        try {
            await blacklistFilesystemEntry(entryId);
            entryAction = { ...entryAction, [entryId]: "done" };
            toast.success(`"${displayName}" blacklisted — searching for a replacement`);
            await onChanged?.();
        } catch {
            const next = { ...entryAction };
            delete next[entryId];
            entryAction = next;
            toast.error("Failed to blacklist broken file");
        }
    }

    const summaryTone = $derived.by(() => {
        if (!report) return "border-border bg-muted/40 text-foreground";
        if (report.overallStatus === "UNHEALTHY") {
            return "border-destructive/40 bg-destructive/10 text-destructive";
        }
        if (report.overallStatus === "UNKNOWN") {
            return "border-border bg-muted/50 text-foreground";
        }
        if (report.overallStatus === "REFRESHED") {
            return "border-primary/40 bg-primary/10 text-primary";
        }
        return "border-primary/30 bg-primary/10 text-foreground";
    });

    const summaryHeadline = $derived.by(() => {
        if (!report) return "";
        if (report.totalFiles === 0) return "No downloaded files";
        if (report.unhealthyCount > 0) {
            return `${report.unhealthyCount} ${report.unhealthyCount === 1 ? "file has" : "files have"} issues`;
        }
        if (report.unknownCount > 0) {
            return `${report.unknownCount} ${report.unknownCount === 1 ? "file" : "files"} could not be verified`;
        }
        if (report.refreshedCount > 0) {
            return "All files healthy (expired links refreshed)";
        }
        return `All ${report.checkedFiles} checked ${report.checkedFiles === 1 ? "file is" : "files are"} healthy`;
    });
</script>

{#if visible}
    {#if !hideTrigger}
        <Hint label="Check live Usenet & Debrid file health for {title ?? 'this item'}">
            <Button
                {size}
                variant="secondary"
                aria-label="Check health for {title ?? 'this item'}"
                onclick={() => (open = true)}
                class="border-border text-muted-foreground hover:bg-muted hover:text-foreground border bg-transparent {label
                    ? 'px-4'
                    : 'px-2'} {className}">
                <HeartPulse class="h-3.5 w-3.5 {label ? 'mr-1.5' : ''}" />
                {label ?? ""}
            </Button>
        </Hint>
    {/if}

    <Dialog.Root bind:open>
        <Dialog.Content class="w-[calc(100vw-1.5rem)] max-w-xl">
            <Dialog.Header>
                <Dialog.Title class="pr-6">Health check · {title ?? "Media item"}</Dialog.Title>
                <Dialog.Description>
                    Live NNTP segment &amp; Debrid stream link verification.
                </Dialog.Description>
            </Dialog.Header>

            {#if loading && !report}
                <div class="text-muted-foreground flex items-center gap-2 py-4 text-sm">
                    <LoaderCircle class="h-4 w-4 animate-spin" />
                    Probing Usenet articles &amp; Debrid stream links…
                </div>
            {:else if error}
                <div
                    class="border-destructive/40 bg-destructive/10 text-destructive rounded-md border px-3 py-2 text-sm">
                    {error}
                </div>
            {:else if report}
                <div class={cn("rounded-md border px-3 py-2.5", summaryTone)}>
                    <div class="flex flex-wrap items-center justify-between gap-2">
                        <p class="font-medium">{summaryHeadline}</p>
                        {#if report.totalFiles > 0}
                            <div class="text-muted-foreground flex flex-wrap gap-x-2 text-xs">
                                <span>{report.healthyCount} healthy</span>
                                {#if report.refreshedCount > 0}
                                    <span>· {report.refreshedCount} refreshed</span>
                                {/if}
                                {#if report.unhealthyCount > 0}
                                    <span class="text-destructive"
                                        >· {report.unhealthyCount} broken</span>
                                {/if}
                                {#if report.unknownCount > 0}
                                    <span>· {report.unknownCount} unverified</span>
                                {/if}
                            </div>
                        {/if}
                    </div>
                    {#if report.totalFiles === 0}
                        <p class="text-muted-foreground mt-1 text-xs">
                            No media filesystem entries are attached to this item yet.
                        </p>
                    {:else if report.truncated}
                        <p class="text-muted-foreground mt-1 text-xs">
                            Checked the first {report.checkedFiles} of {report.totalFiles} files. Check
                            a specific season or episode for the remainder.
                        </p>
                    {/if}
                </div>

                {#if report.files.length > 0}
                    <div class="divide-border max-h-[55vh] divide-y overflow-y-auto pr-1">
                        {#each report.files as file (file.entryId)}
                            {@const badge = healthStatusBadge(file.status)}
                            {@const action = entryAction[file.entryId]}
                            <div class="flex flex-col gap-2 py-2.5 sm:flex-row sm:items-start sm:justify-between">
                                <div class="min-w-0 flex-1 space-y-1">
                                    <div class="flex flex-wrap items-center gap-1.5">
                                        {#if file.itemLabel}
                                            <span class="text-foreground text-xs font-semibold">
                                                {file.itemLabel}
                                            </span>
                                        {/if}
                                        <Badge variant="outline" class="text-[10px]">
                                            {healthKindLabel(file.kind)}{#if file.provider}
                                                · {file.provider}{/if}
                                        </Badge>
                                        <Badge variant={badge.variant} class="text-[10px]">
                                            {badge.label}
                                        </Badge>
                                    </div>
                                    <p
                                        class="text-muted-foreground truncate font-mono text-xs"
                                        title={file.filename}>
                                        {file.filename}
                                    </p>
                                    <p class="text-foreground/90 text-xs">{file.detail}</p>
                                </div>

                                {#if file.status === "UNHEALTHY" && canDelete}
                                    <Button
                                        size="sm"
                                        variant="outline"
                                        disabled={action === "working" || action === "done"}
                                        onclick={() =>
                                            void blacklistEntry(
                                                file.entryId,
                                                file.itemLabel ?? file.filename
                                            )}
                                        class="border-destructive/40 text-destructive hover:bg-destructive/10 h-7 shrink-0 gap-1.5 self-start px-2.5 text-xs">
                                        {#if action === "working"}
                                            <LoaderCircle class="h-3 w-3 animate-spin" />
                                            Replacing…
                                        {:else if action === "done"}
                                            Blacklisted
                                        {:else}
                                            <Ban class="h-3 w-3" />
                                            Blacklist &amp; Replace
                                        {/if}
                                    </Button>
                                {/if}
                            </div>
                        {/each}
                    </div>
                {/if}
            {/if}

            <Dialog.Footer class="flex-row justify-between gap-2 sm:justify-between">
                <Button
                    size="sm"
                    variant="outline"
                    disabled={loading}
                    onclick={() => void runCheck()}
                    class="gap-1.5">
                    <RefreshCw class={cn("h-3.5 w-3.5", loading && "animate-spin")} />
                    {loading ? "Checking…" : "Re-run check"}
                </Button>
                <Button size="sm" variant="secondary" onclick={() => (open = false)}>Close</Button>
            </Dialog.Footer>
        </Dialog.Content>
    </Dialog.Root>
{/if}
