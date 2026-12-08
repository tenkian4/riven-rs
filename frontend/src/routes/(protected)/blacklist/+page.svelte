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
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import X from "@lucide/svelte/icons/x";
    import Undo2 from "@lucide/svelte/icons/undo-2";
    import {
        BLACKLISTED_STREAMS_QUERY,
        REMOVE_BLACKLISTED_STREAMS_MUTATION,
        type BlacklistedStream,
        type BlacklistedStreamsResponse,
        type RemoveBlacklistedStreamsResponse
    } from "./queries.js";

    const PAGE_SIZE = 25;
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
    let rows = $state<BlacklistedStream[]>([]);
    let total = $state(0);
    let loading = $state(true);
    let error = $state<string | null>(null);

    // A selection is a set of "item:stream" keys; it survives paging but is
    // dropped when the filter changes, so "remove selected" never reaches rows
    // the person can no longer see.
    let selected = $state<Record<string, true>>({});
    let confirm = $state<BlacklistedStream[] | null>(null);
    let retryAfter = $state(true);
    let removing = $state(false);

    const totalPages = $derived(Math.max(1, Math.ceil(total / PAGE_SIZE)));
    const keyOf = (row: Pick<BlacklistedStream, "mediaItemId" | "streamId">) =>
        `${row.mediaItemId}:${row.streamId}`;
    const selectedCount = $derived(Object.keys(selected).length);
    const pageSelected = $derived(rows.length > 0 && rows.every((row) => keyOf(row) in selected));

    async function load() {
        loading = true;
        try {
            const data = await gqlClient<BlacklistedStreamsResponse>(BLACKLISTED_STREAMS_QUERY, {
                search: search.trim() || null,
                permanent: scope === "all" ? null : scope === "permanent",
                source: sourceFilter === "all" ? null : sourceFilter.toUpperCase(),
                mediaItemId: itemId,
                page: pageNumber,
                pageSize: PAGE_SIZE
            });
            rows = data.blacklistedStreams.items;
            total = data.blacklistedStreams.total;
            error = null;
            // Removing the last row of the final page leaves it empty: step back.
            if (rows.length === 0 && pageNumber > 1 && total > 0) pageNumber = totalPages;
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
            selected = {};
            load();
        }, 300);
    }

    function setScope(next: Scope) {
        if (next === scope) return;
        scope = next;
        pageNumber = 1;
        selected = {};
        load();
    }

    function setSource(next: SourceFilter) {
        if (next === sourceFilter) return;
        sourceFilter = next;
        pageNumber = 1;
        selected = {};
        load();
    }

    function clearItem() {
        goto(resolve("/(protected)/blacklist"), { replaceState: true });
    }

    function goToPage(next: number) {
        pageNumber = next;
        load();
    }

    function toggleRow(row: BlacklistedStream, on: boolean) {
        const key = keyOf(row);
        if (on) selected[key] = true;
        else delete selected[key];
    }

    function togglePage(on: boolean) {
        for (const row of rows) toggleRow(row, on);
    }

    function askRemove(targets: BlacklistedStream[]) {
        if (targets.length === 0) return;
        confirm = targets;
        retryAfter = true;
    }

    function askRemoveSelected() {
        // Selected rows on other pages aren't loaded, so name them by key only.
        askRemove(
            Object.keys(selected).map((key) => {
                const [mediaItemId, streamId] = key.split(":").map(Number);
                const known = rows.find((row) => keyOf(row) === key);
                return (
                    known ??
                    ({
                        mediaItemId,
                        streamId,
                        itemTitle: `Item ${mediaItemId}`,
                        itemType: "",
                        infoHash: "",
                        permanent: false,
                        source: "TORRENT"
                    } as BlacklistedStream)
                );
            })
        );
    }

    async function remove() {
        if (!confirm) return;
        removing = true;
        try {
            const result = await gqlClient<RemoveBlacklistedStreamsResponse>(
                REMOVE_BLACKLISTED_STREAMS_MUTATION,
                {
                    entries: confirm.map(({ mediaItemId, streamId }) => ({
                        mediaItemId,
                        streamId
                    })),
                    retry: retryAfter
                }
            );
            const count = result.removeBlacklistedStreams;
            toast.success(
                `Removed ${count} ${count === 1 ? "entry" : "entries"} from the blacklist` +
                    (retryAfter && count > 0 ? "; retrying those items" : "")
            );
            for (const target of confirm) delete selected[keyOf(target)];
            confirm = null;
            await load();
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Couldn't remove from the blacklist");
        } finally {
            removing = false;
        }
    }

    function episodeTag(row: BlacklistedStream) {
        if (row.itemType === "episode" && row.seasonNumber != null && row.episodeNumber != null) {
            return `S${String(row.seasonNumber).padStart(2, "0")}E${String(row.episodeNumber).padStart(2, "0")}`;
        }
        if (row.itemType === "season" && row.seasonNumber != null) return `Season ${row.seasonNumber}`;
        return null;
    }

    // Loads on arrival and again whenever the item filter in the URL changes
    // (e.g. following another title's Blacklist link). `load` is untracked so
    // its own reads of the filters don't re-run this effect.
    $effect(() => {
        void itemId;
        untrack(() => {
            pageNumber = 1;
            selected = {};
            load();
        });
    });
</script>

<PageShell>
    <div class="flex flex-col gap-1">
        <h1 class="text-2xl font-semibold">Blacklist</h1>
        <p class="text-muted-foreground text-sm">
            Releases Riven will not pick again for an item. Take one off to let it be considered
            again — handy when a release was rejected by mistake.
        </p>
    </div>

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
        {#if selectedCount > 0}
            <Button size="sm" onclick={askRemoveSelected}>
                <Undo2 class="mr-1.5 h-4 w-4" />
                Remove {selectedCount} selected
            </Button>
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
        <div class="rounded-md border border-red-500/30 bg-red-500/10 px-3 py-2 text-sm text-red-200">
            {error}
        </div>
    {/if}

    {#if loading && rows.length === 0}
        <div class="text-muted-foreground flex items-center gap-2 text-sm">
            <LoaderCircle class="h-4 w-4 animate-spin" /> Loading…
        </div>
    {:else if rows.length === 0 && !error}
        <div class="text-muted-foreground rounded-lg border border-dashed p-8 text-center text-sm">
            {itemId !== null
                ? `Nothing is blacklisted for ${itemName}.`
                : search.trim() || scope !== "all" || sourceFilter !== "all"
                  ? "Nothing matches that filter."
                  : "The blacklist is empty. Releases appear here when you reject a download or the health check finds one broken."}
        </div>
    {:else}
        <!-- Tablet and up: a table. -->
        <div class="hidden overflow-x-auto rounded-lg border md:block">
            <Table.Root>
                <Table.Header>
                    <Table.Row>
                        <Table.Head class="w-10">
                            <Checkbox
                                aria-label="Select every row on this page"
                                checked={pageSelected}
                                onCheckedChange={(on: boolean) => togglePage(!!on)} />
                        </Table.Head>
                        <Table.Head>Item</Table.Head>
                        <Table.Head>Release</Table.Head>
                        <Table.Head>Reason</Table.Head>
                        <Table.Head class="whitespace-nowrap">Size</Table.Head>
                        <Table.Head>Kind</Table.Head>
                        <Table.Head class="text-right">Action</Table.Head>
                    </Table.Row>
                </Table.Header>
                <Table.Body>
                    {#each rows as row (keyOf(row))}
                        {const tag = episodeTag(row)}
                        <Table.Row data-state={keyOf(row) in selected ? "selected" : undefined}>
                            <Table.Cell>
                                <Checkbox
                                    aria-label="Select {row.itemTitle}"
                                    checked={keyOf(row) in selected}
                                    onCheckedChange={(on: boolean) => toggleRow(row, !!on)} />
                            </Table.Cell>
                            <Table.Cell class="max-w-64 whitespace-normal">
                                <span class="block font-medium break-words">{row.itemTitle}</span>
                                {#if tag}
                                    <span class="text-muted-foreground font-mono text-xs">{tag}</span>
                                {/if}
                            </Table.Cell>
                            <Table.Cell class="max-w-md whitespace-normal">
                                <span class="block font-mono text-xs break-all">
                                    {row.releaseTitle ?? "Unknown release"}
                                </span>
                                <span class="text-muted-foreground font-mono text-[10px] break-all">
                                    {row.infoHash}
                                </span>
                            </Table.Cell>
                            <Table.Cell class="max-w-56 text-xs whitespace-normal">
                                {#if row.reason}
                                    {row.reason}
                                {:else}
                                    <span class="text-muted-foreground">Not recorded</span>
                                {/if}
                            </Table.Cell>
                            <Table.Cell class="font-mono text-xs whitespace-nowrap">
                                {row.fileSizeBytes ? formatBytes(row.fileSizeBytes) : "—"}
                            </Table.Cell>
                            <Table.Cell>
                                <div class="flex flex-wrap gap-1">
                                    <Badge variant="secondary">
                                        {row.source === "USENET" ? "Usenet" : "Torrent"}
                                    </Badge>
                                    <Badge variant={row.permanent ? "default" : "outline"}>
                                        {row.permanent ? "Permanent" : "Temporary"}
                                    </Badge>
                                </div>
                            </Table.Cell>
                            <Table.Cell class="text-right">
                                <Hint label="Remove from the blacklist so this release can be picked again">
                                    <Button
                                        size="sm"
                                        variant="outline"
                                        aria-label="Remove {row.itemTitle} from the blacklist"
                                        onclick={() => askRemove([row])}>
                                        <Undo2 class="h-3.5 w-3.5" />
                                    </Button>
                                </Hint>
                            </Table.Cell>
                        </Table.Row>
                    {/each}
                </Table.Body>
            </Table.Root>
        </div>

        <!-- Phones: one stacked card per entry, so nothing scrolls sideways. -->
        <ul class="divide-y rounded-lg border md:hidden">
            {#each rows as row (keyOf(row))}
                {const tag = episodeTag(row)}
                <li class="flex gap-3 p-3">
                    <Checkbox
                        class="mt-0.5"
                        aria-label="Select {row.itemTitle}"
                        checked={keyOf(row) in selected}
                        onCheckedChange={(on: boolean) => toggleRow(row, !!on)} />
                    <div class="flex min-w-0 flex-1 flex-col gap-1.5">
                        <span class="text-sm font-medium break-words">
                            {row.itemTitle}{#if tag}<span class="text-muted-foreground font-mono text-xs">
                                    · {tag}</span>{/if}
                        </span>
                        <span class="font-mono text-xs break-all">
                            {row.releaseTitle ?? "Unknown release"}
                        </span>
                        <span class="text-xs">
                            <span class="text-muted-foreground">Why:</span>
                            {row.reason ?? "Not recorded"}
                        </span>
                        <div class="flex flex-wrap items-center gap-2">
                            <Badge variant="secondary">
                                {row.source === "USENET" ? "Usenet" : "Torrent"}
                            </Badge>
                            <Badge variant={row.permanent ? "default" : "outline"}>
                                {row.permanent ? "Permanent" : "Temporary"}
                            </Badge>
                            {#if row.fileSizeBytes}
                                <span class="text-muted-foreground font-mono text-xs">
                                    {formatBytes(row.fileSizeBytes)}
                                </span>
                            {/if}
                        </div>
                        <div>
                            <Button size="sm" variant="outline" onclick={() => askRemove([row])}>
                                <Undo2 class="mr-1.5 h-3.5 w-3.5" /> Remove
                            </Button>
                        </div>
                    </div>
                </li>
            {/each}
        </ul>

        <div class="flex items-center justify-between text-sm">
            <span class="text-muted-foreground">{total} {total === 1 ? "entry" : "entries"}</span>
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
                Remove {confirm?.length ?? 0}
                {confirm?.length === 1 ? "release" : "releases"} from the blacklist?
            </Dialog.Title>
            <Dialog.Description>
                They can be picked again the next time the affected items are scraped.
            </Dialog.Description>
        </Dialog.Header>
        {#if confirm && confirm.length <= 5}
            <ul class="text-muted-foreground flex flex-col gap-1 text-sm">
                {#each confirm as target (keyOf(target))}
                    <li class="truncate">{target.releaseTitle ?? target.itemTitle}</li>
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
