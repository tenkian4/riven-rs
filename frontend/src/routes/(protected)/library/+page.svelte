<script lang="ts">
    import { tick, onDestroy, untrack } from "svelte";
    import { page } from "$app/state";
    import type { PageProps } from "./$types";
    import { Input } from "#lib/components/ui/input/index.js";

    import ListItem from "#lib/components/list-item.svelte";
    import PortraitCardSkeleton from "#lib/components/media/portrait-card-skeleton.svelte";
    import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
    import Search from "@lucide/svelte/icons/search";
    import { Button } from "#lib/components/ui/button/index.js";
    import ListChecks from "@lucide/svelte/icons/list-checks";
    import * as Select from "#lib/components/ui/select/index.js";
    import { ItemStore } from "#lib/stores/library-items.svelte.js";
    import { can } from "#lib/permissions.js";
    import SelectionBar from "#lib/components/selection-bar.svelte";
    import * as Pagination from "#lib/components/ui/pagination/index.js";
    import { toast } from "svelte-sonner";
    import { goto } from "$app/navigation";
    import { resolve } from "$app/paths";
    import PageShell from "#lib/components/page-shell.svelte";
    import { subscribeToRivenMediaEvents } from "#lib/services/riven-live-updates.js";
    import { gqlClient } from "#lib/graphql-client.js";
    import {
        ITEMS_QUERY,
        ITEM_IDS_QUERY,
        itemsQueryVariables,
        transformItems,
        type GqlItemsPage,
        type LibraryItem
    } from "./items";

    let { data }: PageProps = $props();
    let liveItems = $state.raw<LibraryItem[]>([]);
    let liveLimit = $state(20);
    let liveTotalItems = $state(0);
    let loading = $state(true);
    let typeOptions = $state.raw<{ value: string; label: string }[]>([]);
    let stateOptions = $state.raw<{ value: string; label: string }[]>([]);

    const sortOptions = [
        { value: "date_desc", label: "Newest Added" },
        { value: "date_asc", label: "Oldest Added" },
        { value: "title_asc", label: "Title (A–Z)" },
        { value: "title_desc", label: "Title (Z–A)" }
    ] as const;

    const MAX_LIMIT = 100;
    const TARGET_LIMITS = [24, 48, 72, 96] as const;

    function getGridColumns(width: number): number {
        if (width >= 1536) return 9; // 2xl
        if (width >= 1280) return 7; // xl
        if (width >= 1024) return 5; // lg
        if (width >= 768) return 4; // md
        if (width >= 640) return 3; // sm
        return 2;
    }

    function getLimitOptions(cols: number): { value: number; rows: number }[] {
        const maxRows = Math.floor(MAX_LIMIT / cols);
        const seen = new Set<number>();
        const options: { value: number; rows: number }[] = [];
        for (const target of TARGET_LIMITS) {
            const rows = Math.max(1, Math.min(maxRows, Math.round(target / cols)));
            const value = rows * cols;
            if (!seen.has(value)) {
                seen.add(value);
                options.push({ value, rows });
            }
        }
        return options;
    }

    let gridColumns = $state(4);
    const limitOptions = $derived(getLimitOptions(gridColumns));

    let debounceTimer: ReturnType<typeof setTimeout> | undefined;

    // Editable copy of the URL filters; re-synced when navigation changes them,
    // except while a debounced search is pending (don't clobber typing).
    let formData = $state(untrack(() => ({ ...data.search })));
    $effect.pre(() => {
        const next = data.search;
        if (untrack(() => debounceTimer === undefined)) formData = { ...next };
    });

    const itemsStore = new ItemStore();

    let formElement: HTMLFormElement;

    // Each action is gated on its own capability, as the API gates it; the
    // selection UI appears only if the caller can do at least one of them.
    const canReset = $derived(can(page.data.permissions, "RESET_ITEMS"));
    const canRetry = $derived(can(page.data.permissions, "RETRY_ITEMS"));
    const canPause = $derived(can(page.data.permissions, "PAUSE_ITEMS"));
    const canDelete = $derived(can(page.data.permissions, "DELETE_ITEMS"));
    const canSelect = $derived(canReset || canRetry || canPause || canDelete);

    // Ids of the items on this page, and whether every one is selected.
    const pageIds = $derived(
        liveItems.map((item) => item.rivenId).filter((id): id is number => id != null)
    );
    const pageSelected = $derived(pageIds.length > 0 && pageIds.every((id) => itemsStore.has(id)));
    // Offer "select all N" once this page is ticked and more items match the filter.
    const canSelectAllMatching = $derived(pageSelected && liveTotalItems > itemsStore.count);
    let selectingAll = $state(false);

    function togglePage() {
        if (pageSelected) itemsStore.removeMany(pageIds);
        else itemsStore.addMany(pageIds);
    }

    /** Select every item matching the current filters, across all pages. */
    async function selectAllMatching() {
        selectingAll = true;
        try {
            const { types, search: text, states } = itemsQueryVariables(formData);
            const result = await gqlClient<{ itemIds: number[] }>(ITEM_IDS_QUERY, {
                types,
                search: text,
                states
            });
            itemsStore.addMany(result.itemIds);
            if (result.itemIds.length < liveTotalItems) {
                toast.info(
                    `Selected the first ${result.itemIds.length.toLocaleString()} of ${liveTotalItems.toLocaleString()} matching items.`
                );
            }
        } catch (e) {
            toast.error(e instanceof Error ? e.message : "Couldn't select every matching item");
        } finally {
            selectingAll = false;
        }
    }

    function search() {
        // A new filter shows different items: don't carry the old selection over,
        // or an action could reach items that are no longer on screen.
        itemsStore.clear();
        const url = new URL(page.url.href);

        if (formData.search) {
            url.searchParams.set("search", formData.search);
        } else {
            url.searchParams.delete("search");
        }

        url.searchParams.delete("type");
        if (formData.type?.length) {
			for (const type of formData.type) {
				url.searchParams.append("type", type);
			}
        }

        url.searchParams.delete("states");
        if (formData.states?.length) {
			for (const state of formData.states) {
				url.searchParams.append("states", state);
			}
        }

        if (formData.sort && formData.sort !== "date_desc") {
            url.searchParams.set("sort", formData.sort);
        } else {
            url.searchParams.delete("sort");
        }

        if (formData.limit && formData.limit !== 24) {
            url.searchParams.set("limit", String(formData.limit));
        } else {
            url.searchParams.delete("limit");
        }

        // Reset to page 1 on search/filter/sort/limit change
        url.searchParams.set("page", "1");
        formData.page = 1;

        const libraryPath = resolve("library");
        goto(url.search ? `${libraryPath}${url.search}` : libraryPath, {
            reset: false
        });
    }

    function handleSearchInput() {
        clearTimeout(debounceTimer);
        debounceTimer = setTimeout(() => {
            debounceTimer = undefined;
            search();
        }, 300);
    }

    onDestroy(() => {
        clearTimeout(debounceTimer);
        debounceTimer = undefined;
    });

    function selectedOptionLabels(
        values: string[] | undefined,
        options: { value: string; label: string }[],
        fallback: string
    ) {
        if (!values?.length) {
            return fallback;
        }

        const labels = values
            .map((value) => options.find((option) => option.value === value)?.label)
            .filter((label): label is string => label !== undefined);

        return labels.length > 0 ? labels.join(", ") : fallback;
    }

    async function refreshLiveLibrary() {
        const result = await gqlClient<{ items: GqlItemsPage }>(
            ITEMS_QUERY,
            itemsQueryVariables(formData)
        );

        liveItems = transformItems(result.items.items);
        liveLimit = result.items.limit;
        liveTotalItems = result.items.totalItems;
    }

    // Resolve the streamed Promise from the server load into local state.
    $effect(() => {
        let cancelled = false;
        loading = true;

        Promise.resolve(data.pageData)
            .then((d) => {
                if (cancelled || !d) return;
                liveItems = d.items;
                liveLimit = d.limit;
                liveTotalItems = d.totalItems;
                typeOptions = d.typeOptions;
                stateOptions = d.stateOptions;

                if (typeof window !== "undefined" && !page.url.searchParams.has("limit")) {
                    const defaultLimit = getLimitOptions(getGridColumns(window.innerWidth))[0].value;
                    if (defaultLimit !== d.limit) {
                        formData.limit = defaultLimit;
                        void refreshLiveLibrary();
                    }
                }
            })
            .finally(() => {
                if (!cancelled) loading = false;
            });

        return () => {
            cancelled = true;
        };
    });

    $effect(() => {
        if (typeof window === "undefined") return;
        const updateColumns = () => {
            gridColumns = getGridColumns(window.innerWidth);
        };
        updateColumns();

        const queries = [640, 768, 1024, 1280, 1536].map((bp) =>
            window.matchMedia(`(min-width: ${bp}px)`)
        );
        for (const mq of queries) {
            mq.addEventListener("change", updateColumns);
        }
        return () => {
            for (const mq of queries) {
                mq.removeEventListener("change", updateColumns);
            }
        };
    });

    $effect(() => {
        return subscribeToRivenMediaEvents(refreshLiveLibrary);
    });
</script>

<svelte:head>
    <title>Library - Riven</title>
</svelte:head>

<!-- Immersive Background -->
<div class="pointer-events-none fixed inset-0 z-0">
    <div class="bg-primary/5 absolute top-[-20%] left-[-10%] h-150 w-150 rounded-full blur-[120px]">
    </div>
</div>

<PageShell width="wide" class="relative z-10 flex min-h-screen flex-col overflow-x-hidden bg-transparent">
    <div class="relative z-10 flex w-full flex-col gap-8">
        <!-- Header Section -->
        <header class="flex flex-col justify-between gap-6 md:flex-row md:items-end">
            <div class="space-y-2">
                <h1
                    class="text-foreground text-3xl font-bold tracking-tight sm:text-4xl lg:text-5xl">
                    Library
                </h1>
                <div class="text-muted-foreground flex items-center gap-2">
                    <span class="font-mono text-xs tracking-widest uppercase">Index</span>
                    <span class="bg-border h-px w-8"></span>
                    <span class="text-primary font-mono text-sm"
                        >{liveTotalItems.toLocaleString()} items</span>
                    {#if canSelect && liveTotalItems > 0}
                        <Button
                            variant="ghost"
                            size="sm"
                            class="text-muted-foreground hover:bg-accent hover:text-foreground h-7 rounded-lg px-2 text-xs"
                            onclick={togglePage}>
                            <ListChecks class="mr-1 h-3.5 w-3.5" />
                            {pageSelected ? "Deselect page" : "Select page"}
                        </Button>
                    {/if}
                </div>
            </div>

            <!-- Compact Filter Bar -->
            <form
                method="GET"
                bind:this={formElement}
                class="border-border bg-card/70 flex flex-wrap items-center gap-2 rounded-2xl border p-2 shadow-lg backdrop-blur-md md:gap-3">
                <!-- Search Input -->
                <div class="group relative min-w-0 flex-1 md:flex-initial">
                    <Search
                        class="text-muted-foreground group-focus-within:text-foreground absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 transition-colors" />
                    <div class="w-full md:w-64">
                        <Input
                            name="search"
                            aria-label="Search library"
                            bind:value={formData.search}
                            placeholder="Search..."
                            oninput={handleSearchInput}
                            class="placeholder:text-muted-foreground hover:bg-muted/50 focus:bg-muted/80 h-10 rounded-xl border-transparent bg-transparent pl-9 transition-all" />
                    </div>
                </div>

                <div class="bg-border mx-1 hidden h-6 w-px md:block"></div>

                <!-- Filters -->
                <div class="min-w-25">
                    <Select.Root
                        type="multiple"
                        bind:value={formData.type}
                        onValueChange={async () => {
                            await tick();
                            search();
                        }}
                        name="type">
                        <Select.Trigger
                            aria-label="Type"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 border-0 bg-transparent">
                            {selectedOptionLabels(formData.type, typeOptions, "Type")}
                        </Select.Trigger>
                        <Select.Content>
                            {#each typeOptions as option (option.value)}
                                <Select.Item value={option.value} label={option.label} />
                            {/each}
                        </Select.Content>
                    </Select.Root>
                </div>

                <div class="min-w-25">
                    <Select.Root
                        type="multiple"
                        bind:value={formData.states}
                        onValueChange={async () => {
                            await tick();
                            search();
                        }}
                        name="states">
                        <Select.Trigger
                            aria-label="State"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 border-0 bg-transparent">
                            {selectedOptionLabels(formData.states, stateOptions, "State")}
                        </Select.Trigger>
                        <Select.Content>
                            {#each stateOptions as option (option.value)}
                                <Select.Item value={option.value} label={option.label} />
                            {/each}
                        </Select.Content>
                    </Select.Root>
                </div>

                <div class="bg-border mx-1 hidden h-6 w-px md:block"></div>

                <!-- Sort -->
                <div class="min-w-36">
                    <Select.Root
                        type="single"
                        bind:value={formData.sort}
                        onValueChange={async () => {
                            await tick();
                            search();
                        }}
                        name="sort">
                        <Select.Trigger
                            aria-label="Sort by"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 gap-1.5 border-0 bg-transparent">
                            <ArrowUpDown class="size-3.5 shrink-0" />
                            <span class="truncate">
                                {sortOptions.find((o) => o.value === formData.sort)?.label ??
                                    "Newest Added"}
                            </span>
                        </Select.Trigger>
                        <Select.Content>
                            {#each sortOptions as option (option.value)}
                                <Select.Item value={option.value} label={option.label} />
                            {/each}
                        </Select.Content>
                    </Select.Root>
                </div>

                <!-- Per page -->
                <div class="min-w-24">
                    <Select.Root
                        type="single"
                        value={String(formData.limit)}
                        onValueChange={async (val) => {
                            const n = Number(val);
                            if (Number.isInteger(n) && n >= 1) {
                                formData.limit = n;
                                await tick();
                                search();
                            }
                        }}>
                        <Select.Trigger
                            aria-label="Items per page"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 border-0 bg-transparent tabular-nums">
                            {formData.limit} / page
                        </Select.Trigger>
                        <Select.Content>
                            {#each limitOptions as option (option.value)}
                                <Select.Item
                                    value={String(option.value)}
                                    label="{option.value} / page ({option.rows} {option.rows === 1
                                        ? 'row'
                                        : 'rows'})" />
                            {/each}
                        </Select.Content>
                    </Select.Root>
                </div>

                <!-- Hidden inputs for pagination -->
                <input type="hidden" name="page" value={formData.page} />
                <input type="hidden" name="limit" value={formData.limit} />
                <input type="hidden" name="sort" value={formData.sort} />
            </form>
        </header>

        <!-- Content Grid -->
        {#if loading && liveItems.length === 0}
            <div
                class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-7 2xl:grid-cols-9">
                {#each { length: gridColumns * 2 }, i}
                    <div class="aspect-2/3 w-full">
                        <PortraitCardSkeleton />
                    </div>
                {/each}
            </div>
        {:else if liveTotalItems > 0}
            <div
                class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-7 2xl:grid-cols-9">
                {#each liveItems as item, i (item.rivenId)}
                    <div
                        class="animate-in fade-in slide-in-from-bottom-4 fill-mode-backwards duration-700"
                        style="animation-delay: {i * 30}ms">
                        <ListItem
                            data={item}
                            indexer={item.indexer}
                            type={item.type}
                            isSelectable={canSelect}
                            selectStore={itemsStore}
                            class="aspect-2/3 w-full" />
                    </div>
                {/each}
            </div>

            <!-- Pagination -->
            <div class="flex justify-center pt-8">
                <Pagination.Root
                    count={liveTotalItems}
                    perPage={liveLimit}
                    bind:page={formData.page}>
                    {#snippet children({ pages, currentPage })}
                        <Pagination.Content>
                            <Pagination.Item>
                                <Pagination.PrevButton
                                    onclick={async () => {
                                        await tick();
                                        formElement.requestSubmit();
                                    }}
                                    class="border-border hover:bg-accent" />
                            </Pagination.Item>
                            {#each pages as page (page.key)}
                                {#if page.type === "ellipsis"}
                                    <Pagination.Item><Pagination.Ellipsis /></Pagination.Item>
                                {:else}
                                    <Pagination.Item>
                                        <Pagination.Link
                                            {page}
                                            isActive={currentPage === page.value}
                                            onclick={async () => {
                                                await tick();
                                                formElement.requestSubmit();
                                            }}
                                            class="data-selected:bg-primary data-selected:text-primary-foreground hover:bg-accent border-transparent">
                                            {page.value}
                                        </Pagination.Link>
                                    </Pagination.Item>
                                {/if}
                            {/each}
                            <Pagination.Item>
                                <Pagination.NextButton
                                    onclick={async () => {
                                        await tick();
                                        formElement.requestSubmit();
                                    }}
                                    class="border-border hover:bg-accent" />
                            </Pagination.Item>
                        </Pagination.Content>
                    {/snippet}
                </Pagination.Root>
            </div>
        {:else}
            <div
                class="flex min-h-[50vh] flex-1 flex-col items-center justify-center space-y-4 text-center">
                <div
                    class="border-border bg-card flex h-24 w-24 items-center justify-center rounded-full border">
                    <Search class="text-muted-foreground h-10 w-10" />
                </div>
                <div>
                    <h3 class="text-foreground text-xl font-medium">No items found</h3>
                    <p class="text-muted-foreground mx-auto mt-2 max-w-sm">
                        We couldn't find anything matching your search. Try adjusting the filters or
                        search term.
                    </p>
                </div>
                <Button
                    variant="outline"
                    onclick={() => goto(resolve("library"))}>
                    Clear all filters
                </Button>
            </div>
        {/if}

        <SelectionBar store={itemsStore} onDone={refreshLiveLibrary}>
            {#snippet extra()}
                {#if canSelectAllMatching}
                    <button
                        type="button"
                        disabled={selectingAll}
                        onclick={selectAllMatching}
                        class="text-primary text-sm underline disabled:opacity-60">
                        {#if selectingAll}
                            Selecting…
                        {:else}
                            Select all {liveTotalItems.toLocaleString()} matching
                        {/if}
                    </button>
                {/if}
            {/snippet}
        </SelectionBar>
    </div>
</PageShell>

<style>
    .fill-mode-backwards {
        animation-fill-mode: backwards;
    }
</style>
