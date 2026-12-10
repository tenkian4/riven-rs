<script lang="ts">
    import { untrack } from "svelte";
    import { goto } from "$app/navigation";
    import { page } from "$app/state";
    import { resolve } from "$app/paths";
    import { toast } from "svelte-sonner";
    import { gqlClient } from "#lib/graphql-client.js";
    import { formatBytes } from "#lib/helpers.js";
    import { cn } from "#lib/utils.js";
    import PageShell from "#lib/components/page-shell.svelte";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Checkbox } from "#lib/components/ui/checkbox/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import { Label } from "#lib/components/ui/label/index.js";
    import * as Table from "#lib/components/ui/table/index.js";
    import Hint from "#lib/components/hint.svelte";
    import ChevronRight from "@lucide/svelte/icons/chevron-right";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import X from "@lucide/svelte/icons/x";
    import Undo2 from "@lucide/svelte/icons/undo-2";
    import {
        BLACKLISTED_RELEASES_QUERY,
        BLACKLISTED_STREAMS_QUERY,
        REMOVE_BLACKLISTED_STREAMS_MATCHING_MUTATION,
        REMOVE_BLACKLISTED_STREAMS_MUTATION,
        type BlacklistedRelease,
        type BlacklistedReleasesResponse,
        type BlacklistedStream,
        type BlacklistedStreamsResponse,
        type RemoveBlacklistedStreamsMatchingResponse,
        type RemoveBlacklistedStreamsResponse
    } from "./queries.js";

    const PAGE_SIZE = 25;
    /** The most entries one expanded release lists (the API's page-size cap). */
    const ENTRY_LIMIT = 200;

    type Scope = "all" | "permanent" | "temporary";
    const SCOPES: { value: Scope; label: string; hint: string }[] = [
        { value: "all", label: "All", hint: "Every blacklisted release" },
        {
            value: "permanent",
            label: "Permanent",
            hint: "Rejected downloads and releases the health check found broken. They survive re-scrapes."
        },
        {
            value: "temporary",
            label: "Temporary",
            hint: "Cleared automatically the next time the item is scraped."
        }
    ];

    type SourceFilter = "all" | "usenet" | "torrent";
    const SOURCES: { value: SourceFilter; label: string }[] = [
        { value: "all", label: "Any source" },
        { value: "usenet", label: "Usenet" },
        { value: "torrent", label: "Torrent" }
    ];

    // `?item=<riven id>&title=<display name>` narrows the list to one title and
    // everything beneath it; the Blacklist links on the details pages set it.
    const itemId = $derived.by(() => {
        const raw = Number(page.url.searchParams.get("item"));
        return Number.isInteger(raw) && raw > 0 ? raw : null;
    });
    const itemName = $derived(page.url.searchParams.get("title") ?? "this title");

    let scope = $state<Scope>("all");
    let sourceFilter = $state<SourceFilter>("all");
    let search = $state("");
    let pageNumber = $state(1);
    /** One row per release; a season pack blacklisted for nine episodes is one. */
    let releases = $state<BlacklistedRelease[]>([]);
    let total = $state(0);
    /** Individual (item, release) entries matching the filter — what "all" clears. */
    let totalEntries = $state(0);
    let loading = $state(true);
    let error = $state<string | null>(null);

    // Expanding a release lists the items it is blacklisted for (fetched on demand).
    type Expansion = { loading: boolean; error: string | null; entries: BlacklistedStream[] };
    let expanded = $state<Record<number, Expansion>>({});

    // A selection is a set of releases; it survives paging but is dropped when
    // the filter changes, so "remove selected" never reaches rows the person can
    // no longer see. The objects are kept so the confirmation can count entries.
    let selected = $state<Record<number, BlacklistedRelease>>({});
    // "Select all N" (every release matching the current filter, across pages).
    // The removal then runs on the server against the filter, not a list of ids.
    let allMatching = $state(false);

    type Confirm =
        | { kind: "all" }
        | { kind: "releases"; releases: BlacklistedRelease[] }
        | { kind: "entries"; entries: BlacklistedStream[] };
    let confirm = $state<Confirm | null>(null);
    let retryAfter = $state(false);
    let removing = $state(false);

    const totalPages = $derived(Math.max(1, Math.ceil(total / PAGE_SIZE)));
    const selectedReleaseCount = $derived(allMatching ? total : Object.keys(selected).length);
    const isSelected = (release: BlacklistedRelease) =>
        allMatching || release.streamId in selected;
    const pageSelected = $derived(releases.length > 0 && releases.every(isSelected));
    // Offer "select all N" once a whole page is ticked and there is more than a page.
    const canSelectAllMatching = $derived(!allMatching && pageSelected && total > releases.length);
    const hasFilter = $derived(
        itemId !== null || scope !== "all" || sourceFilter !== "all" || search.trim() !== ""
    );
    /** The current filter in words, for the confirmation. */
    const filterSummary = $derived(
        [
            itemId !== null ? `for ${itemName}` : null,
            scope !== "all" ? scope : null,
            sourceFilter !== "all" ? sourceFilter : null,
            search.trim() ? `matching “${search.trim()}”` : null
        ]
            .filter(Boolean)
            .join(", ")
    );

    const plural = (n: number, one: string, many: string) =>
        `${n.toLocaleString()} ${n === 1 ? one : many}`;

    /** The filter arguments every query and bulk removal shares. */
    const filterVariables = $derived({
        search: search.trim() || null,
        permanent: scope === "all" ? null : scope === "permanent",
        source: sourceFilter === "all" ? null : sourceFilter.toUpperCase(),
        mediaItemId: itemId
    });

    async function load() {
        loading = true;
        try {
            const data = await gqlClient<BlacklistedReleasesResponse>(BLACKLISTED_RELEASES_QUERY, {
                ...filterVariables,
                page: pageNumber,
                pageSize: PAGE_SIZE
            });
            releases = data.blacklistedReleases.items;
            total = data.blacklistedReleases.total;
            totalEntries = data.blacklistedReleases.totalEntries;
            error = null;
            // Removing the last row of the final page leaves it empty: step back.
            if (releases.length === 0 && pageNumber > 1 && total > 0) pageNumber = totalPages;
        } catch (e) {
            error = e instanceof Error ? e.message : "Failed to load the blacklist";
        } finally {
            loading = false;
        }
    }

    // Typing is debounced; a scope change or a page turn loads at once.
    let searchTimer: ReturnType<typeof setTimeout> | undefined;
    function onSearchInput() {
        clearTimeout(searchTimer);
        searchTimer = setTimeout(() => {
            pageNumber = 1;
            clearSelection();
            expanded = {};
            load();
        }, 300);
    }

    function setScope(next: Scope) {
        if (next === scope) return;
        scope = next;
        pageNumber = 1;
        clearSelection();
        expanded = {};
        load();
    }

    function setSource(next: SourceFilter) {
        if (next === sourceFilter) return;
        sourceFilter = next;
        pageNumber = 1;
        clearSelection();
        expanded = {};
        load();
    }

    function clearItem() {
        goto(resolve("/(protected)/blacklist"), { replaceState: true });
    }

    function goToPage(next: number) {
        pageNumber = next;
        load();
    }

    async function toggleExpand(release: BlacklistedRelease) {
        const id = release.streamId;
        if (id in expanded) {
            delete expanded[id];
            return;
        }
        expanded[id] = { loading: true, error: null, entries: [] };
        try {
            const data = await gqlClient<BlacklistedStreamsResponse>(BLACKLISTED_STREAMS_QUERY, {
                ...filterVariables,
                streamIds: [id],
                page: 1,
                pageSize: ENTRY_LIMIT
            });
            expanded[id] = { loading: false, error: null, entries: data.blacklistedStreams.items };
        } catch (e) {
            expanded[id] = {
                loading: false,
                error: e instanceof Error ? e.message : "Couldn't load the entries",
                entries: []
            };
        }
    }

    function toggleRelease(release: BlacklistedRelease, on: boolean) {
        if (allMatching) {
            // Leaving "all matching" mode: fall back to the releases on this page, minus this one.
            allMatching = false;
            selected = {};
            for (const r of releases) if (r !== release) selected[r.streamId] = r;
            if (on) selected[release.streamId] = release;
            return;
        }
        if (on) selected[release.streamId] = release;
        else delete selected[release.streamId];
    }

    function togglePage(on: boolean) {
        allMatching = false;
        if (!on) selected = {};
        for (const release of releases) toggleRelease(release, on);
    }

    function selectAllMatching() {
        allMatching = true;
        selected = {};
    }

    function clearSelection() {
        allMatching = false;
        selected = {};
    }

    function askRemoveReleases(targets: BlacklistedRelease[]) {
        if (targets.length === 0) return;
        confirm = { kind: "releases", releases: targets };
        retryAfter = false;
    }

    function askRemoveEntry(entry: BlacklistedStream) {
        confirm = { kind: "entries", entries: [entry] };
        retryAfter = false;
    }

    function askRemoveSelected() {
        if (allMatching) {
            confirm = { kind: "all" };
            retryAfter = false;
            return;
        }
        askRemoveReleases(Object.values(selected));
    }

    async function remove() {
        const target = confirm;
        if (!target) return;
        removing = true;
        try {
            let count: number;
            if (target.kind === "entries") {
                const result = await gqlClient<RemoveBlacklistedStreamsResponse>(
                    REMOVE_BLACKLISTED_STREAMS_MUTATION,
                    {
                        entries: target.entries.map(({ mediaItemId, streamId }) => ({
                            mediaItemId,
                            streamId
                        })),
                        retry: retryAfter
                    }
                );
                count = result.removeBlacklistedStreams;
                for (const entry of target.entries) delete expanded[entry.streamId];
            } else {
                // Releases (or all of them) go through the server-side filter, so a
                // release is lifted for every item it is blacklisted for under it.
                const result = await gqlClient<RemoveBlacklistedStreamsMatchingResponse>(
                    REMOVE_BLACKLISTED_STREAMS_MATCHING_MUTATION,
                    {
                        ...filterVariables,
                        streamIds:
                            target.kind === "releases"
                                ? target.releases.map((r) => r.streamId)
                                : null,
                        retry: retryAfter
                    }
                );
                count = result.removeBlacklistedStreamsMatching;
                if (target.kind === "all") {
                    expanded = {};
                    pageNumber = 1;
                } else {
                    for (const release of target.releases) delete expanded[release.streamId];
                }
                clearSelection();
            }
            toast.success(
                `Removed ${plural(count, "entry", "entries")} from the blacklist` +
                    (retryAfter && count > 0 ? "; retrying those items" : "")
            );
            confirm = null;
            await load();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Couldn't remove from the blacklist");
        } finally {
            removing = false;
        }
    }

    function entryTag(entry: BlacklistedStream) {
        if (entry.itemType === "episode" && entry.seasonNumber != null && entry.episodeNumber != null) {
            return `S${String(entry.seasonNumber).padStart(2, "0")}E${String(entry.episodeNumber).padStart(2, "0")}`;
        }
        if (entry.itemType === "season" && entry.seasonNumber != null) {
            return `Season ${entry.seasonNumber}`;
        }
        return entry.itemType === "movie" ? "Movie" : entry.itemType === "show" ? "Whole show" : "";
    }

    /** "9 episodes", "1 movie", "2 seasons, 9 episodes"… what the release is blacklisted for. */
    function scopeText(r: BlacklistedRelease) {
        const parts = [
            r.movieCount > 0 ? plural(r.movieCount, "movie", "movies") : null,
            r.showCount > 0 ? plural(r.showCount, "whole show", "whole shows") : null,
            r.seasonCount > 0 ? plural(r.seasonCount, "season", "seasons") : null,
            r.episodeCount > 0 ? plural(r.episodeCount, "episode", "episodes") : null
        ].filter(Boolean);
        return parts.join(", ");
    }

    const titleText = (r: BlacklistedRelease) =>
        r.titleCount > 1 ? `${r.titleCount.toLocaleString()} titles` : r.itemTitle;

    const kindText = (r: BlacklistedRelease) =>
        r.permanentCount === r.entryCount
            ? "Permanent"
            : r.permanentCount === 0
              ? "Temporary"
              : "Mixed";

    // Loads on arrival and again whenever the item filter in the URL changes
    // (e.g. following another title's Blacklist link). `load` is untracked so
    // its own reads of the filters don't re-run this effect.
    $effect(() => {
        void itemId;
        untrack(() => {
            pageNumber = 1;
            clearSelection();
            expanded = {};
            load();
        });
    });

    /** Entries affected by the open confirmation, for its wording. */
    const confirmEntries = $derived.by(() => {
        if (!confirm) return 0;
        if (confirm.kind === "all") return totalEntries;
        if (confirm.kind === "releases") {
            return confirm.releases.reduce((sum, r) => sum + r.entryCount, 0);
        }
        return confirm.entries.length;
    });
</script>

{#snippet kindBadges(r: BlacklistedRelease)}
    <div class="flex flex-wrap gap-1">
        <Badge variant="secondary">{r.source === "USENET" ? "Usenet" : "Torrent"}</Badge>
        <Badge variant={kindText(r) === "Temporary" ? "outline" : "default"}>{kindText(r)}</Badge>
    </div>
{/snippet}

{#snippet reasonText(r: BlacklistedRelease)}
    {#if r.reasons.length === 0}
        <span class="text-muted-foreground">Not recorded</span>
    {:else}
        <span title={r.reasons.join("\n")}>
            {r.reasons[0]}{#if r.reasons.length > 1}<span class="text-muted-foreground">
                    {" "}+{r.reasons.length - 1} more</span>{/if}
        </span>
    {/if}
{/snippet}

{#snippet entryList(r: BlacklistedRelease)}
    {@const detail = expanded[r.streamId]}
    {#if detail}
        <div class="bg-muted/20 flex flex-col gap-1 px-3 py-2 text-xs">
            {#if detail.loading}
                <span class="text-muted-foreground flex items-center gap-2">
                    <LoaderCircle class="h-3.5 w-3.5 animate-spin" /> Loading…
                </span>
            {:else if detail.error}
                <span class="text-red-300">{detail.error}</span>
            {:else}
                {#each detail.entries as entry (entry.mediaItemId)}
                    <div class="flex flex-wrap items-center gap-x-3 gap-y-1 py-0.5">
                        <span class="min-w-24 font-mono">{entryTag(entry)}</span>
                        <span class="text-muted-foreground min-w-0 flex-1 break-words">
                            {entry.reason ?? "Not recorded"}
                        </span>
                        <Badge variant={entry.permanent ? "default" : "outline"}>
                            {entry.permanent ? "Permanent" : "Temporary"}
                        </Badge>
                        <Button
                            size="sm"
                            variant="ghost"
                            class="h-7 px-2"
                            aria-label="Remove {entryTag(entry) || entry.itemTitle} from the blacklist"
                            onclick={() => askRemoveEntry(entry)}>
                            <Undo2 class="h-3.5 w-3.5" />
                        </Button>
                    </div>
                {/each}
                {#if r.entryCount > detail.entries.length}
                    <span class="text-muted-foreground">
                        Showing the first {detail.entries.length.toLocaleString()} of
                        {r.entryCount.toLocaleString()}.
                    </span>
                {/if}
            {/if}
        </div>
    {/if}
{/snippet}

<svelte:head>
    <title>Blacklist - Riven</title>
</svelte:head>

<PageShell width="standard">
    <header class="border-border/60 flex flex-col gap-1 border-b pb-5">
        <h1 class="text-3xl font-bold tracking-tight">Blacklist</h1>
        <p class="text-muted-foreground text-sm">
            Releases Riven will not pick again for an item. A release blacklisted for several items
            (a season pack, say) is one row; expand it to see them. Take one off to let it be
            considered again — handy when a release was rejected by mistake.
        </p>
    </header>

    <div class="flex flex-wrap items-center gap-3">
        <div class="bg-muted/40 inline-flex rounded-md border p-0.5">
            {#each SCOPES as option (option.value)}
                <Hint label={option.hint}>
                    <button
                        type="button"
                        aria-pressed={scope === option.value}
                        onclick={() => setScope(option.value)}
                        class={cn(
                            "rounded px-3 py-1 text-sm transition-colors",
                            scope === option.value
                                ? "bg-background text-foreground shadow-sm"
                                : "text-muted-foreground hover:text-foreground"
                        )}>{option.label}</button>
                </Hint>
            {/each}
        </div>
        <div class="bg-muted/40 inline-flex rounded-md border p-0.5">
            {#each SOURCES as option (option.value)}
                <button
                    type="button"
                    aria-pressed={sourceFilter === option.value}
                    onclick={() => setSource(option.value)}
                    class={cn(
                        "rounded px-3 py-1 text-sm transition-colors",
                        sourceFilter === option.value
                            ? "bg-background text-foreground shadow-sm"
                            : "text-muted-foreground hover:text-foreground"
                    )}>{option.label}</button>
            {/each}
        </div>
        <Input
            type="search"
            placeholder="Search title, release, reason or hash…"
            class="max-w-sm min-w-48 flex-1"
            aria-label="Search the blacklist"
            bind:value={search}
            oninput={onSearchInput} />
        {#if selectedReleaseCount > 0}
            <Button size="sm" onclick={askRemoveSelected}>
                <Undo2 class="mr-1.5 h-4 w-4" />
                Remove {selectedReleaseCount.toLocaleString()} selected
            </Button>
            <Button size="sm" variant="ghost" onclick={clearSelection}>Clear selection</Button>
        {/if}
    </div>

    {#if itemId !== null}
        <div class="bg-muted/40 flex w-fit max-w-full items-center gap-2 rounded-md border px-3 py-1.5 text-sm">
            <span class="truncate">Showing the blacklist for <strong>{itemName}</strong></span>
            <button
                type="button"
                aria-label="Show the whole blacklist"
                title="Show the whole blacklist"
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

    {#if loading && releases.length === 0}
        <div class="text-muted-foreground flex items-center gap-2 text-sm">
            <LoaderCircle class="h-4 w-4 animate-spin" /> Loading…
        </div>
    {:else if releases.length === 0 && !error}
        <div class="text-muted-foreground rounded-lg border border-dashed p-8 text-center text-sm">
            {itemId !== null
                ? `Nothing is blacklisted for ${itemName}.`
                : hasFilter
                  ? "Nothing matches that filter."
                  : "The blacklist is empty. Releases appear here when you reject a download or the health check finds one broken."}
        </div>
    {:else}
        {#if canSelectAllMatching || allMatching}
            <div
                class="bg-muted/40 flex flex-wrap items-center gap-x-3 gap-y-1 rounded-md border px-3 py-2 text-sm">
                {#if allMatching}
                    <span>
                        All <strong>{plural(total, "release", "releases")}</strong>
                        ({plural(totalEntries, "entry", "entries")}) matching this filter are selected.
                    </span>
                    <button type="button" class="text-primary underline" onclick={clearSelection}>
                        Clear selection
                    </button>
                {:else}
                    <span>All {releases.length} releases on this page are selected.</span>
                    <button type="button" class="text-primary underline" onclick={selectAllMatching}>
                        Select all {plural(total, "release", "releases")}
                        ({plural(totalEntries, "entry", "entries")})
                        {hasFilter ? "matching this filter" : ""}
                    </button>
                {/if}
            </div>
        {/if}

        <!-- Tablet and up: a table. -->
        <div class="hidden overflow-x-auto rounded-lg border md:block">
            <Table.Root>
                <Table.Header>
                    <Table.Row>
                        <Table.Head class="w-10">
                            <Checkbox
                                aria-label="Select every release on this page"
                                checked={pageSelected}
                                onCheckedChange={(on: boolean) => togglePage(!!on)} />
                        </Table.Head>
                        <Table.Head>Release</Table.Head>
                        <Table.Head>Blacklisted for</Table.Head>
                        <Table.Head>Reason</Table.Head>
                        <Table.Head class="whitespace-nowrap">Size</Table.Head>
                        <Table.Head>Kind</Table.Head>
                        <Table.Head class="text-right">Action</Table.Head>
                    </Table.Row>
                </Table.Header>
                <Table.Body>
                    {#each releases as release (release.streamId)}
                        <Table.Row data-state={isSelected(release) ? "selected" : undefined}>
                            <Table.Cell>
                                <Checkbox
                                    aria-label="Select {release.releaseTitle ?? release.infoHash}"
                                    checked={isSelected(release)}
                                    onCheckedChange={(on: boolean) => toggleRelease(release, !!on)} />
                            </Table.Cell>
                            <Table.Cell class="max-w-md whitespace-normal">
                                <span class="block font-mono text-xs break-all">
                                    {release.releaseTitle ?? "Unknown release"}
                                </span>
                                <span class="text-muted-foreground font-mono text-[10px] break-all">
                                    {release.infoHash}
                                </span>
                            </Table.Cell>
                            <Table.Cell class="max-w-64 whitespace-normal">
                                <button
                                    type="button"
                                    class="flex w-full items-start gap-1 text-left"
                                    aria-expanded={release.streamId in expanded}
                                    aria-label="Show the items {release.releaseTitle ?? 'this release'} is blacklisted for"
                                    onclick={() => toggleExpand(release)}>
                                    <ChevronRight
                                        class={cn(
                                            "mt-0.5 h-4 w-4 shrink-0 transition-transform",
                                            release.streamId in expanded && "rotate-90"
                                        )} />
                                    <span class="min-w-0">
                                        <span class="block font-medium break-words">
                                            {titleText(release)}
                                        </span>
                                        <span class="text-muted-foreground block text-xs">
                                            {scopeText(release)}
                                        </span>
                                    </span>
                                </button>
                            </Table.Cell>
                            <Table.Cell class="max-w-56 text-xs whitespace-normal">
                                {@render reasonText(release)}
                            </Table.Cell>
                            <Table.Cell class="font-mono text-xs whitespace-nowrap">
                                {release.fileSizeBytes ? formatBytes(release.fileSizeBytes) : "—"}
                            </Table.Cell>
                            <Table.Cell>{@render kindBadges(release)}</Table.Cell>
                            <Table.Cell class="text-right">
                                <Hint
                                    label="Remove this release from the blacklist for all {release.entryCount.toLocaleString()} {release.entryCount === 1 ? 'item' : 'items'}, so it can be picked again">
                                    <Button
                                        size="sm"
                                        variant="outline"
                                        aria-label="Remove {release.releaseTitle ?? release.infoHash} from the blacklist"
                                        onclick={() => askRemoveReleases([release])}>
                                        <Undo2 class="h-3.5 w-3.5" />
                                    </Button>
                                </Hint>
                            </Table.Cell>
                        </Table.Row>
                        {#if release.streamId in expanded}
                            <Table.Row class="hover:bg-transparent">
                                <Table.Cell colspan={7} class="p-0 whitespace-normal">
                                    {@render entryList(release)}
                                </Table.Cell>
                            </Table.Row>
                        {/if}
                    {/each}
                </Table.Body>
            </Table.Root>
        </div>

        <!-- Phones: one stacked card per release, so nothing scrolls sideways. -->
        <ul class="divide-y rounded-lg border md:hidden">
            {#each releases as release (release.streamId)}
                <li class="flex flex-col">
                    <div class="flex gap-3 p-3">
                        <Checkbox
                            class="mt-0.5"
                            aria-label="Select {release.releaseTitle ?? release.infoHash}"
                            checked={isSelected(release)}
                            onCheckedChange={(on: boolean) => toggleRelease(release, !!on)} />
                        <div class="flex min-w-0 flex-1 flex-col gap-1.5">
                            <span class="font-mono text-xs break-all">
                                {release.releaseTitle ?? "Unknown release"}
                            </span>
                            <button
                                type="button"
                                class="flex items-start gap-1 text-left text-sm"
                                aria-expanded={release.streamId in expanded}
                                onclick={() => toggleExpand(release)}>
                                <ChevronRight
                                    class={cn(
                                        "mt-0.5 h-4 w-4 shrink-0 transition-transform",
                                        release.streamId in expanded && "rotate-90"
                                    )} />
                                <span class="min-w-0">
                                    <span class="font-medium break-words">{titleText(release)}</span>
                                    <span class="text-muted-foreground text-xs">
                                        · {scopeText(release)}</span>
                                </span>
                            </button>
                            <span class="text-xs">
                                <span class="text-muted-foreground">Why:</span>
                                {@render reasonText(release)}
                            </span>
                            <div class="flex flex-wrap items-center gap-2">
                                {@render kindBadges(release)}
                                {#if release.fileSizeBytes}
                                    <span class="text-muted-foreground font-mono text-xs">
                                        {formatBytes(release.fileSizeBytes)}
                                    </span>
                                {/if}
                            </div>
                            <div>
                                <Button
                                    size="sm"
                                    variant="outline"
                                    onclick={() => askRemoveReleases([release])}>
                                    <Undo2 class="mr-1.5 h-3.5 w-3.5" /> Remove
                                </Button>
                            </div>
                        </div>
                    </div>
                    {@render entryList(release)}
                </li>
            {/each}
        </ul>

        <div class="flex items-center justify-between text-sm">
            <span class="text-muted-foreground">
                {plural(total, "release", "releases")}
                {#if totalEntries !== total}
                    · {plural(totalEntries, "entry", "entries")}
                {/if}
            </span>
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

<Dialog.Root
    open={confirm !== null}
    onOpenChange={(isOpen) => {
        if (!isOpen && !removing) confirm = null;
    }}>
    <Dialog.Content class="sm:max-w-md">
        <Dialog.Header>
            <Dialog.Title>
                {#if confirm?.kind === "all"}
                    Remove {plural(total, "release", "releases")} from the blacklist?
                {:else if confirm?.kind === "releases"}
                    Remove {plural(confirm.releases.length, "release", "releases")} from the blacklist?
                {:else}
                    Remove this entry from the blacklist?
                {/if}
            </Dialog.Title>
            <Dialog.Description>
                {#if confirm?.kind === "all"}
                    {hasFilter
                        ? `Every release ${filterSummary} will be removed, not just the ones on this page.`
                        : "No filter is applied, so this clears the entire blacklist."}
                {/if}
                {#if confirm?.kind !== "entries"}
                    That lifts {plural(confirmEntries, "entry", "entries")}, one for each item a
                    release is blacklisted for.
                {/if}
                They can be picked again the next time the affected items are scraped.
            </Dialog.Description>
        </Dialog.Header>
        {#if confirm?.kind === "releases" && confirm.releases.length <= 5}
            <ul class="text-muted-foreground flex flex-col gap-1 text-sm">
                {#each confirm.releases as target (target.streamId)}
                    <li class="truncate">{target.releaseTitle ?? target.infoHash}</li>
                {/each}
            </ul>
        {:else if confirm?.kind === "entries"}
            <ul class="text-muted-foreground flex flex-col gap-1 text-sm">
                {#each confirm.entries as target (target.mediaItemId)}
                    <li class="truncate">{target.itemTitle} {entryTag(target)}</li>
                {/each}
            </ul>
        {/if}
        <div class="flex items-center gap-2">
            <Checkbox id="retry-after" bind:checked={retryAfter} />
            <Label for="retry-after" class="text-sm">Also retry these items now</Label>
        </div>
        <Dialog.Footer>
            <Button variant="outline" disabled={removing} onclick={() => (confirm = null)}>
                Cancel
            </Button>
            <Button disabled={removing} onclick={remove}>
                {#if removing}<LoaderCircle class="mr-1.5 h-4 w-4 animate-spin" />{/if}
                Remove
            </Button>
        </Dialog.Footer>
    </Dialog.Content>
</Dialog.Root>
