<script lang="ts">
    import { page } from "$app/state";
    import { resolve } from "$app/paths";
    import { can } from "#lib/permissions.js";
    import { gqlClient } from "#lib/graphql-client.js";
    import { relativeTime } from "#lib/helpers.js";
    import {
        RIVEN_TIMELINE_BY_TMDB_QUERY,
        RIVEN_TIMELINE_BY_TVDB_QUERY
    } from "#lib/services/riven-media.js";
    import { cn } from "#lib/utils.js";
    import {
        buildItemTimeline,
        formatTimelineTimestamp,
        type TimelineActivityInput,
        type TimelineEntry,
        type TimelineEntryKind,
        type TimelineItemSnapshot,
        type TimelineMilestoneKey,
        type TimelineTone
    } from "#lib/utils/item-timeline.js";
    import { Button, type ButtonSize } from "#lib/components/ui/button/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
    import CalendarClock from "@lucide/svelte/icons/calendar-clock";
    import CircleAlert from "@lucide/svelte/icons/circle-alert";
    import CirclePlus from "@lucide/svelte/icons/circle-plus";
    import Clock from "@lucide/svelte/icons/clock";
    import ExternalLink from "@lucide/svelte/icons/external-link";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import Search from "@lucide/svelte/icons/search";
    import SearchX from "@lucide/svelte/icons/search-x";
    import Sparkles from "@lucide/svelte/icons/sparkles";
    import type { Component } from "svelte";

    interface Props {
        /** The riven media item id (not a TMDB/TVDB id). */
        itemId: number | string | null | undefined;
        /** Metadata indexer to query item timestamps with. */
        indexer: "tmdb" | "tvdb" | null | undefined;
        /** External TMDB/TVDB id corresponding to `indexer`. */
        externalId: string | null | undefined;
        /** Display title for the dialog header and Activity filter link. */
        title: string | null | undefined;
        label?: string;
        size?: ButtonSize;
        class?: string;
        open?: boolean;
        hideTrigger?: boolean;
    }

    let {
        itemId,
        indexer,
        externalId,
        title,
        label = "Timeline",
        size = "sm",
        class: className = "",
        open = $bindable(false),
        hideTrigger = false
    }: Props = $props();

    const ITEM_ACTIVITY_QUERY = `
        query ItemTimelineActivity($mediaItemId: Int!, $pageSize: Int) {
            activityEvents(mediaItemId: $mediaItemId, page: 1, pageSize: $pageSize) {
                items {
                    id
                    at
                    kind
                    seasonNumber
                    episodeNumber
                    detail
                }
            }
        }
    `;

    const TONE_DOT: Record<TimelineTone, string> = {
        info: "bg-sky-500 text-sky-400 border-sky-500/40",
        accent: "bg-violet-500 text-violet-400 border-violet-500/40",
        success: "bg-emerald-500 text-emerald-400 border-emerald-500/40",
        warning: "bg-amber-500 text-amber-400 border-amber-500/40",
        danger: "bg-red-500 text-red-400 border-red-500/40"
    };

    const MILESTONE_TONE: Record<TimelineMilestoneKey, string> = {
        added: "border-sky-500/60 bg-sky-500/15 text-sky-400",
        indexed: "border-blue-500/60 bg-blue-500/15 text-blue-400",
        scraped: "border-amber-500/60 bg-amber-500/15 text-amber-400",
        downloaded: "border-emerald-500/60 bg-emerald-500/15 text-emerald-400"
    };

    const ENTRY_ICON: Record<TimelineEntryKind, Component> = {
        ADDED: CirclePlus,
        REQUESTED: CirclePlus,
        INDEXED: Sparkles,
        SCRAPED: Search,
        NO_RELEASES: SearchX,
        SCRAPE_FAILED: CircleAlert,
        DOWNLOADED: ArrowDownToLine,
        DOWNLOAD_FAILED: CircleAlert,
        INDEX_FAILED: CircleAlert,
        WAITING_RELEASE: CalendarClock
    };

    let loading = $state(false);
    let error = $state<string | null>(null);
    let snapshot = $state<TimelineItemSnapshot | null>(null);
    let events = $state<TimelineActivityInput[]>([]);
    let requestSeq = 0;

    const canViewActivity = $derived(can(page.data.permissions, "RETRY_ITEMS"));
    const timeline = $derived(snapshot ? buildItemTimeline(snapshot, events) : null);
    const activityHref = $derived.by(() => {
        if (itemId == null) return null;
        const query = new URLSearchParams({
            item: String(itemId),
            ...(title ? { title } : {})
        }).toString();
        return `${resolve("/(protected)/activity")}?${query}`;
    });

    async function load() {
        if (itemId == null && (!indexer || !externalId)) {
            error = "No library identifier is available for this item.";
            return;
        }

        const seq = ++requestSeq;
        loading = true;
        error = null;

        try {
            const snapshotPromise =
                indexer && externalId
                    ? gqlClient<{
                          mediaItemFullByTmdb?: TimelineItemSnapshot | null;
                          mediaItemFullByTvdb?: TimelineItemSnapshot | null;
                      }>(
                          indexer === "tmdb"
                              ? RIVEN_TIMELINE_BY_TMDB_QUERY
                              : RIVEN_TIMELINE_BY_TVDB_QUERY,
                          indexer === "tmdb"
                              ? { tmdbId: externalId }
                              : { tvdbId: externalId }
                      )
                    : Promise.resolve(null);

            const activityPromise =
                canViewActivity && itemId != null
                    ? gqlClient<{
                          activityEvents: { items: TimelineActivityInput[] };
                      }>(ITEM_ACTIVITY_QUERY, {
                          mediaItemId: Number(itemId),
                          pageSize: 50
                      }).catch(() => null)
                    : Promise.resolve(null);

            const [snapshotRes, activityRes] = await Promise.all([
                snapshotPromise,
                activityPromise
            ]);

            if (seq !== requestSeq) return;

            const loadedSnapshot =
                indexer === "tmdb"
                    ? snapshotRes?.mediaItemFullByTmdb
                    : snapshotRes?.mediaItemFullByTvdb;

            snapshot = loadedSnapshot ?? null;
            events = activityRes?.activityEvents?.items ?? [];

            if (!snapshot) {
                error = "This item is no longer in the Riven library.";
            }
        } catch (e) {
            if (seq !== requestSeq) return;
            error = e instanceof Error ? e.message : "Failed to load item timeline.";
        } finally {
            if (seq === requestSeq) {
                loading = false;
            }
        }
    }

    $effect(() => {
        if (open) {
            void load();
        }
    });

    function fullTimestamp(iso: string | null, dateOnly = false): string {
        if (!iso) return "Not reached yet";
        if (dateOnly) {
            return new Date(`${iso}T00:00:00Z`).toLocaleDateString(undefined, {
                timeZone: "UTC",
                dateStyle: "long"
            });
        }
        return new Date(iso).toLocaleString();
    }

    function entryTitleColor(entry: TimelineEntry): string {
        if (entry.tone === "danger") return "text-red-400";
        if (entry.tone === "warning") return "text-amber-300";
        return "text-foreground";
    }
</script>

{#if itemId != null}
    {#if !hideTrigger}
        <Button
            {size}
            variant="secondary"
            onclick={() => (open = true)}
            class="border-border text-muted-foreground hover:bg-muted hover:text-foreground border bg-transparent px-4 {className}">
            <Clock class="mr-1.5 h-3.5 w-3.5" />
            {label}
        </Button>
    {/if}

    <Dialog.Root bind:open>
        <Dialog.Content class="sm:max-w-xl">
            <Dialog.Header>
                <Dialog.Title class="flex items-center gap-2">
                    <Clock class="text-primary h-4 w-4 shrink-0" />
                    <span class="truncate">Timeline — {title ?? "Media Item"}</span>
                </Dialog.Title>
                <Dialog.Description>
                    Lifecycle milestones and recorded pipeline events.
                </Dialog.Description>
            </Dialog.Header>

            {#if loading && !timeline}
                <div class="text-muted-foreground flex items-center gap-2 py-6 text-sm">
                    <LoaderCircle class="h-4 w-4 animate-spin" /> Loading timeline…
                </div>
            {:else if error && !timeline}
                <div class="rounded-md border border-red-500/30 bg-red-500/10 px-3 py-2 text-sm text-red-200">
                    {error}
                </div>
            {:else if timeline}
                <!-- 4-step permanent lifecycle milestones -->
                <div class="border-border/70 bg-muted/25 rounded-lg border p-3.5">
                    <div class="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                        {#each timeline.milestones as step (step.key)}
                            <div
                                title={fullTimestamp(step.at)}
                                class={cn(
                                    "rounded-md border px-2.5 py-2 transition-colors",
                                    step.reached
                                        ? "border-border/80 bg-background/60"
                                        : "border-border/40 bg-background/20 opacity-55"
                                )}>
                                <div class="flex items-center gap-1.5">
                                    <span
                                        class={cn(
                                            "inline-flex h-2.5 w-2.5 shrink-0 rounded-full border",
                                            step.reached
                                                ? MILESTONE_TONE[step.key]
                                                : "border-muted-foreground/40 bg-transparent"
                                        )}></span>
                                    <span class="text-foreground text-xs font-semibold">
                                        {step.label}
                                    </span>
                                </div>
                                <p class="text-muted-foreground mt-1 text-[11px] tabular-nums">
                                    {formatTimelineTimestamp(step.at)}
                                </p>
                                {#if step.detail}
                                    <p class="text-muted-foreground/80 truncate text-[10px]">
                                        {step.detail}
                                    </p>
                                {/if}
                            </div>
                        {/each}
                    </div>
                </div>

                <!-- Waiting for release callout (streaming date / air date / TBA) -->
                {#if timeline.waitingRelease}
                    {@const waiting = timeline.waitingRelease}
                    <div
                        class="flex items-start gap-2.5 rounded-lg border border-sky-500/35 bg-sky-500/10 px-3 py-2.5 text-xs">
                        <CalendarClock class="mt-0.5 h-4 w-4 shrink-0 text-sky-400" />
                        <div class="min-w-0 flex-1">
                            <div class="flex flex-wrap items-baseline justify-between gap-x-2 gap-y-0.5">
                                <div class="flex flex-wrap items-center gap-1.5">
                                    <span class="text-foreground font-semibold">
                                        {waiting.label}
                                    </span>
                                    {#if waiting.episodeTag}
                                        <span
                                            class="border-sky-500/40 bg-sky-500/15 text-foreground rounded border px-1.5 py-0.5 font-mono text-[10px]">
                                            {waiting.episodeTag}
                                        </span>
                                    {/if}
                                </div>
                                {#if waiting.date}
                                    <span
                                        title={fullTimestamp(waiting.date, waiting.dateOnly)}
                                        class="text-sky-300 tabular-nums font-medium">
                                        {formatTimelineTimestamp(waiting.date, {
                                            dateOnly: waiting.dateOnly
                                        })} · {relativeTime(waiting.date)}
                                    </span>
                                {:else}
                                    <span class="text-muted-foreground font-medium">
                                        Date TBA
                                    </span>
                                {/if}
                            </div>
                            <p class="text-muted-foreground mt-0.5 break-words">
                                {waiting.detail}
                            </p>
                        </div>
                    </div>
                {/if}

                <!-- Event feed summary -->
                <div class="flex items-center justify-between text-xs">
                    <span class="text-muted-foreground font-semibold tracking-wide uppercase">
                        Event log
                    </span>
                    {#if timeline.timeToFirstFile}
                        <span class="text-muted-foreground tabular-nums">
                            Time to first file:
                            <strong class="text-foreground font-medium">
                                {timeline.timeToFirstFile}
                            </strong>
                        </span>
                    {/if}
                </div>

                <!-- Chronological feed -->
                {#if timeline.entries.length === 0}
                    <p class="text-muted-foreground py-4 text-sm">
                        No timeline events recorded yet.
                    </p>
                {:else}
                    <div class="border-border/60 max-h-72 overflow-y-auto rounded-lg border p-3">
                        <ol class="relative flex flex-col gap-3.5">
                            {#each timeline.entries as entry, idx (entry.id)}
                                {@const Icon = ENTRY_ICON[entry.kind]}
                                <li class="relative flex gap-3 pl-1">
                                    {#if idx < timeline.entries.length - 1}
                                        <span
                                            aria-hidden="true"
                                            class="bg-border/70 absolute top-5 bottom-[-16px] left-[13px] w-px">
                                        </span>
                                    {/if}
                                    <span
                                        class={cn(
                                            "bg-background relative z-10 mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border",
                                            TONE_DOT[entry.tone].split(" ").slice(1).join(" ")
                                        )}>
                                        <Icon class="h-3 w-3" />
                                    </span>
                                    <div class="min-w-0 flex-1">
                                        <div class="flex flex-wrap items-baseline justify-between gap-x-2 gap-y-0.5">
                                            <div class="flex flex-wrap items-center gap-1.5">
                                                <span
                                                    class={cn(
                                                        "text-sm font-medium",
                                                        entryTitleColor(entry)
                                                    )}>
                                                    {entry.label}
                                                </span>
                                                {#if entry.episodeTag}
                                                    <span
                                                        class="border-border bg-muted/60 text-foreground rounded border px-1.5 py-0.5 font-mono text-[10px]">
                                                        {entry.episodeTag}
                                                    </span>
                                                {/if}
                                            </div>
                                            <span
                                                title={fullTimestamp(entry.at, entry.dateOnly)}
                                                class="text-muted-foreground text-xs tabular-nums">
                                                {formatTimelineTimestamp(entry.at, {
                                                    dateOnly: entry.dateOnly
                                                })} · {relativeTime(entry.at)}
                                            </span>
                                        </div>
                                        {#if entry.detail}
                                            <p class="text-muted-foreground mt-0.5 text-xs break-words">
                                                {entry.detail}
                                            </p>
                                        {/if}
                                    </div>
                                </li>
                            {/each}
                        </ol>
                    </div>
                {/if}

                <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
                    {#if canViewActivity && activityHref}
                        <a
                            href={activityHref}
                            class="text-primary inline-flex items-center gap-1 hover:underline">
                            Open full item history in Activity
                            <ExternalLink class="h-3 w-3" />
                        </a>
                    {:else}
                        <span class="text-muted-foreground">
                            Showing lifecycle milestones stored with this item.
                        </span>
                    {/if}
                    {#if canViewActivity}
                        <span class="text-muted-foreground">Detailed log kept 90 days</span>
                    {/if}
                </div>
            {/if}
        </Dialog.Content>
    </Dialog.Root>
{/if}
