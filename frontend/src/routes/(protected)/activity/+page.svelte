<script lang="ts">
    import { onMount, untrack } from "svelte";
    import { goto } from "$app/navigation";
    import { page } from "$app/state";
    import { resolve } from "$app/paths";
    import { gqlClient } from "#lib/graphql-client.js";
    import { relativeTime } from "#lib/helpers.js";
    import { cn } from "#lib/utils.js";
    import { subscribeToRivenMediaEvents } from "#lib/services/riven-live-updates.js";
    import PageShell from "#lib/components/page-shell.svelte";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import Hint from "#lib/components/hint.svelte";
    import ArrowDownToLine from "@lucide/svelte/icons/arrow-down-to-line";
    import CircleAlert from "@lucide/svelte/icons/circle-alert";
    import CirclePlus from "@lucide/svelte/icons/circle-plus";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import SearchX from "@lucide/svelte/icons/search-x";
    import Search from "@lucide/svelte/icons/search";
    import X from "@lucide/svelte/icons/x";
    import type { Component } from "svelte";
    import {
        ACTIVITY_QUERY,
        type ActivityEvent,
        type ActivityKind,
        type ActivityResponse
    } from "./queries.js";

    const PAGE_SIZE = 50;

    type Group = "all" | "downloads" | "failures" | "scrapes" | "requests";
    const GROUPS: { value: Group; label: string; hint: string; kinds: ActivityKind[] }[] = [
        { value: "all", label: "All", hint: "Everything that happened", kinds: [] },
        {
            value: "downloads",
            label: "Downloads",
            hint: "Items that finished downloading",
            kinds: ["DOWNLOADED"]
        },
        {
            value: "failures",
            label: "Failures",
            hint: "Scrapes, downloads and lookups that errored",
            kinds: ["SCRAPE_FAILED", "DOWNLOAD_FAILED", "INDEX_FAILED"]
        },
        {
            value: "scrapes",
            label: "Scrapes",
            hint: "Searches for releases — what they found, or that they found nothing",
            kinds: ["SCRAPED", "NO_RELEASES"]
        },
        {
            value: "requests",
            label: "Requests",
            hint: "Titles someone asked for",
            kinds: ["REQUESTED"]
        }
    ];

    // How each kind reads: its words, icon and colour. Failures are red, the one
    // outcome worth noticing at a glance; "found nothing" is amber.
    const KINDS: Record<ActivityKind, { label: string; icon: Component; tone: string }> = {
        REQUESTED: { label: "Requested", icon: CirclePlus, tone: "text-sky-400 bg-sky-500/10" },
        SCRAPED: { label: "Scraped", icon: Search, tone: "text-violet-400 bg-violet-500/10" },
        NO_RELEASES: { label: "No releases", icon: SearchX, tone: "text-amber-400 bg-amber-500/10" },
        SCRAPE_FAILED: {
            label: "Scrape failed",
            icon: CircleAlert,
            tone: "text-red-400 bg-red-500/10"
        },
        DOWNLOADED: {
            label: "Downloaded",
            icon: ArrowDownToLine,
            tone: "text-green-400 bg-green-500/10"
        },
        DOWNLOAD_FAILED: {
            label: "Download failed",
            icon: CircleAlert,
            tone: "text-red-400 bg-red-500/10"
        },
        INDEX_FAILED: {
            label: "Lookup failed",
            icon: CircleAlert,
            tone: "text-red-400 bg-red-500/10"
        }
    };

    // `?item=<riven id>&title=<display name>` narrows to one title and everything
    // beneath it, for links from the details pages.
    const itemId = $derived.by(() => {
        const raw = Number(page.url.searchParams.get("item"));
        return Number.isInteger(raw) && raw > 0 ? raw : null;
    });
    const itemName = $derived(page.url.searchParams.get("title") ?? "this title");

    let group = $state<Group>("all");
    let search = $state("");
    let pageNumber = $state(1);
    let events = $state<ActivityEvent[]>([]);
    let total = $state(0);
    let loading = $state(true);
    let error = $state<string | null>(null);

    const totalPages = $derived(Math.max(1, Math.ceil(total / PAGE_SIZE)));
    const hasFilter = $derived(group !== "all" || search.trim() !== "" || itemId !== null);

    async function load() {
        loading = true;
        try {
            const data = await gqlClient<ActivityResponse>(ACTIVITY_QUERY, {
                kinds: GROUPS.find((g) => g.value === group)?.kinds ?? [],
                search: search.trim() || null,
                mediaItemId: itemId,
                page: pageNumber,
                pageSize: PAGE_SIZE
            });
            events = data.activityEvents.items;
            total = data.activityEvents.total;
            error = null;
            if (events.length === 0 && pageNumber > 1 && total > 0) {
                pageNumber = totalPages;
                await load();
            }
        } catch (e) {
            error = e instanceof Error ? e.message : "Failed to load the activity history";
        } finally {
            loading = false;
        }
    }

    let searchTimer: ReturnType<typeof setTimeout> | undefined;
    function onSearchInput() {
        clearTimeout(searchTimer);
        searchTimer = setTimeout(() => {
            pageNumber = 1;
            load();
        }, 300);
    }

    function setGroup(next: Group) {
        if (next === group) return;
        group = next;
        pageNumber = 1;
        load();
    }

    function goToPage(next: number) {
        pageNumber = next;
        load();
    }

    function clearItem() {
        goto(resolve("/(protected)/activity"), { replaceState: true });
    }

    // Loads on arrival and again when the item filter in the URL changes.
    $effect(() => {
        void itemId;
        untrack(() => {
            pageNumber = 1;
            load();
        });
    });

    // New events arrive as things happen; refresh the first page so the newest
    // show up without a reload. Later pages stay put so reading isn't disturbed.
    onMount(() =>
        subscribeToRivenMediaEvents(() => {
            if (pageNumber === 1) return load();
        }, 1500)
    );

    function tag(event: ActivityEvent) {
        if (event.seasonNumber == null) return "";
        const season = `S${String(event.seasonNumber).padStart(2, "0")}`;
        return event.episodeNumber == null
            ? season
            : `${season}E${String(event.episodeNumber).padStart(2, "0")}`;
    }

    // A season or episode links to its show's page, like a movie to its own.
    function detailsHref(event: ActivityEvent): string | null {
        const mediaType = event.linkType === "movie" ? "movie" : "tv";
        const to = (id: string, query = "") =>
            resolve("/(protected)/details/media/[id]/[mediaType]", { id, mediaType }) + query;
        if (event.tmdbId) return to(event.tmdbId);
        if (event.tvdbId) return to(event.tvdbId, "?indexer=tvdb");
        return null;
    }

    const isFailure = (event: ActivityEvent) =>
        event.kind === "SCRAPE_FAILED" ||
        event.kind === "DOWNLOAD_FAILED" ||
        event.kind === "INDEX_FAILED";
</script>

<svelte:head>
    <title>Activity - Riven</title>
</svelte:head>

<PageShell width="standard">
    <header class="border-border/60 flex flex-col gap-1 border-b pb-5">
        <h1 class="text-3xl font-bold tracking-tight">Activity</h1>
        <p class="text-muted-foreground text-sm">
            What has happened to your library: requests, searches for releases, downloads and
            anything that failed. Kept for 90 days.
        </p>
    </header>

    <div class="flex flex-wrap items-center gap-3">
        <div class="bg-muted/40 inline-flex flex-wrap rounded-md border p-0.5">
            {#each GROUPS as option (option.value)}
                <Hint label={option.hint}>
                    <button
                        type="button"
                        aria-pressed={group === option.value}
                        onclick={() => setGroup(option.value)}
                        class={cn(
                            "rounded px-3 py-1 text-sm transition-colors",
                            group === option.value
                                ? "bg-background text-foreground shadow-sm"
                                : "text-muted-foreground hover:text-foreground"
                        )}>{option.label}</button>
                </Hint>
            {/each}
        </div>
        <Input
            type="search"
            placeholder="Search title, S01E02 or message…"
            class="max-w-sm min-w-48 flex-1"
            aria-label="Search the activity history"
            bind:value={search}
            oninput={onSearchInput} />
    </div>

    {#if itemId !== null}
        <div class="bg-muted/40 flex w-fit max-w-full items-center gap-2 rounded-md border px-3 py-1.5 text-sm">
            <span class="truncate">Showing the activity for <strong>{itemName}</strong></span>
            <button
                type="button"
                aria-label="Show all activity"
                title="Show all activity"
                class="text-muted-foreground hover:text-foreground shrink-0"
                onclick={clearItem}>
                <X class="h-4 w-4" />
            </button>
        </div>
    {/if}

    {#if error}
        <div class="border-destructive/30 bg-destructive/10 text-destructive rounded-md border px-3 py-2 text-sm">
            {error}
        </div>
    {/if}

    {#if loading && events.length === 0}
        <div class="text-muted-foreground flex items-center gap-2 text-sm">
            <LoaderCircle class="h-4 w-4 animate-spin" /> Loading…
        </div>
    {:else if events.length === 0 && !error}
        <div class="text-muted-foreground rounded-lg border border-dashed p-8 text-center text-sm">
            {hasFilter
                ? "Nothing matches that filter."
                : "No activity recorded yet. Requests, scrapes and downloads appear here as they happen."}
        </div>
    {:else}
        <ul class="divide-y rounded-lg border">
            {#each events as event (event.id)}
                {@const kind = KINDS[event.kind]}
                {@const href = detailsHref(event)}
                {@const at = String(event.at)}
                <li class="flex items-start gap-3 p-3">
                    <span
                        class={cn(
                            "mt-0.5 flex h-8 w-8 shrink-0 items-center justify-center rounded-lg",
                            kind.tone
                        )}>
                        <kind.icon class="h-4 w-4" />
                    </span>
                    <div class="flex min-w-0 flex-1 flex-col gap-0.5">
                        <div class="flex flex-wrap items-baseline gap-x-2 gap-y-0.5">
                            {#if href}
                                <a {href} class="font-medium break-words hover:underline">
                                    {event.title}
                                </a>
                            {:else}
                                <span class="font-medium break-words">{event.title}</span>
                            {/if}
                            {#if tag(event)}
                                <span class="text-muted-foreground font-mono text-xs">{tag(event)}</span>
                            {/if}
                            <Badge variant={isFailure(event) ? "destructive" : "secondary"}>
                                {kind.label}
                            </Badge>
                        </div>
                        {#if event.detail}
                            <span
                                class={cn(
                                    "text-sm break-words",
                                    isFailure(event) ? "text-red-300" : "text-muted-foreground"
                                )}>{event.detail}</span>
                        {/if}
                    </div>
                    <time
                        datetime={at}
                        title={new Date(at).toLocaleString()}
                        class="text-muted-foreground shrink-0 text-xs whitespace-nowrap">
                        {relativeTime(at)}
                    </time>
                </li>
            {/each}
        </ul>

        <div class="flex items-center justify-between text-sm">
            <span class="text-muted-foreground">{total.toLocaleString()} events</span>
            {#if total > PAGE_SIZE}
                <div class="flex items-center gap-2">
                    <Button
                        size="sm"
                        variant="outline"
                        disabled={pageNumber <= 1}
                        onclick={() => goToPage(pageNumber - 1)}>Previous</Button>
                    <span class="text-muted-foreground">{pageNumber} / {totalPages}</span>
                    <Button
                        size="sm"
                        variant="outline"
                        disabled={pageNumber >= totalPages}
                        onclick={() => goToPage(pageNumber + 1)}>Next</Button>
                </div>
            {/if}
        </div>
    {/if}
</PageShell>
