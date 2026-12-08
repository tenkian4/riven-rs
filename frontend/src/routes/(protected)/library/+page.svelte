<script lang="ts">
    import { tick, onDestroy, untrack } from "svelte";
    import { page } from "$app/state";
    import type { PageProps } from "./$types";
    import { fly } from "svelte/transition";
    import { cubicOut } from "svelte/easing";
    import type { Component } from "svelte";
    import { Input } from "#lib/components/ui/input/index.js";

    import ListItem from "#lib/components/list-item.svelte";
    import Trash from "@lucide/svelte/icons/trash";
    import Search from "@lucide/svelte/icons/search";
    import X from "@lucide/svelte/icons/x";
    import { Button } from "#lib/components/ui/button/index.js";
    import ListChecks from "@lucide/svelte/icons/list-checks";
    import * as Select from "#lib/components/ui/select/index.js";
    import { ItemStore } from "#lib/stores/library-items.svelte.js";
    import {
        resetItems,
        retryItems,
        removeItems,
        setItemsPaused
    } from "#lib/services/library-mutations.js";
    import { can } from "#lib/permissions.js";
    import * as AlertDialog from "#lib/components/ui/alert-dialog/index.js";
    import Pause from "@lucide/svelte/icons/pause";
    import Play from "@lucide/svelte/icons/play";
    import * as Pagination from "#lib/components/ui/pagination/index.js";
    import Loading2Circle from "@lucide/svelte/icons/loader-2";
    import { toast } from "svelte-sonner";
    import { goto } from "$app/navigation";
    import { resolve } from "$app/paths";
    import PageShell from "#lib/components/page-shell.svelte";
    import { cn } from "#lib/utils.js";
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
    let typeOptions = $state.raw<{ value: string; label: string }[]>([]);
    let stateOptions = $state.raw<{ value: string; label: string }[]>([]);

    let debounceTimer: ReturnType<typeof setTimeout> | undefined;

    // Editable copy of the URL filters; re-synced when navigation changes them,
    // except while a debounced search is pending (don't clobber typing).
    let formData = $state(untrack(() => ({ ...data.search })));
    $effect.pre(() => {
        const next = data.search;
        if (untrack(() => debounceTimer === undefined)) formData = { ...next };
    });

    const itemsStore = new ItemStore();

    let actionInProgress = $state(false);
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

    // Reset and Remove are confirmed first: they change a lot at once and Remove
    // can't be undone. Retry and Pause are harmless to repeat.
    let pendingAction = $state<"reset" | "remove" | null>(null);

    /** Run one bulk action on the selection, then clear it and refresh the list. */
    async function perform(run: (ids: number[]) => Promise<string>) {
        actionInProgress = true;
        try {
            toast.success(await run(itemsStore.items));
            itemsStore.clear();
            await refreshLiveLibrary();
        } catch (e) {
            if (e instanceof Error) toast.error(`Error: ${e.message}`);
            else toast.error("An unknown error occurred");
        } finally {
            actionInProgress = false;
            pendingAction = null;
        }
    }

    const doReset = () =>
        perform(async (ids) => {
            const count = await resetItems(ids);
            return count > 0 ? `Reset ${count.toLocaleString()} items` : "No matching items were reset";
        });
    const doRetry = () =>
        perform(async (ids) => {
            const count = await retryItems(ids);
            return count > 0
                ? `Marked ${count.toLocaleString()} items for retry`
                : "No matching items were marked for retry";
        });
    const doPause = (paused: boolean) =>
        perform(async (ids) => {
            const count = await setItemsPaused(ids, paused);
            return count > 0
                ? `${paused ? "Paused" : "Resumed"} ${count.toLocaleString()} items`
                : `No matching items were ${paused ? "paused" : "resumed"}`;
        });
    const doRemove = () =>
        perform(async (ids) => {
            await removeItems(ids);
            return `Removed ${ids.length.toLocaleString()} items`;
        });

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

        // Reset to page 1 on search/filter change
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

        data.pageData?.then((d) => {
            if (cancelled || !d) return;
            liveItems = d.items;
            liveLimit = d.limit;
            liveTotalItems = d.totalItems;
            typeOptions = d.typeOptions;
            stateOptions = d.stateOptions;
        });

        return () => {
            cancelled = true;
        };
    });

    $effect(() => {
        return subscribeToRivenMediaEvents(refreshLiveLibrary);
    });
</script>

<!-- Immersive Background -->
<div class="pointer-events-none fixed inset-0 z-0">
    <div class="absolute inset-0 bg-linear-to-b from-zinc-900 via-zinc-950 to-black"></div>
    <div class="bg-primary/5 absolute top-[-20%] left-[-10%] h-150 w-150 rounded-full blur-[120px]">
    </div>
    <div
        class="absolute right-[-5%] bottom-[-10%] h-125 w-125 rounded-full bg-blue-500/5 blur-[100px]">
    </div>
</div>

<PageShell class="relative z-10 flex min-h-screen flex-col overflow-x-hidden bg-transparent">
    <div class="relative z-10 mx-auto flex w-full max-w-600 flex-col gap-8">
        <!-- Header Section -->
        <header class="flex flex-col justify-between gap-6 pt-32 md:flex-row md:items-end md:pt-0">
            <div class="space-y-2">
                <h1
                    class="font-serif text-5xl font-medium tracking-tight text-white/90 md:text-7xl">
                    Library
                </h1>
                <div class="flex items-center gap-2 text-zinc-400">
                    <span class="font-mono text-xs tracking-widest uppercase">Index</span>
                    <span class="h-px w-8 bg-zinc-800"></span>
                    <span class="text-primary font-mono text-sm"
                        >{liveTotalItems.toLocaleString()} items</span>
                    {#if canSelect && liveTotalItems > 0}
                        <Button
                            variant="ghost"
                            size="sm"
                            class="h-7 rounded-lg px-2 text-xs text-zinc-400 hover:bg-white/10 hover:text-white"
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
                class="flex flex-wrap items-center gap-2 rounded-2xl border border-white/5 bg-zinc-900/40 p-2 shadow-2xl backdrop-blur-md md:gap-3">
                <!-- Search Input -->
                <div class="group relative">
                    <Search
                        class="absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-zinc-500 transition-colors group-focus-within:text-white" />
                    <div class="w-full md:w-64">
                        <Input
                            name="search"
                            aria-label="Search library"
                            bind:value={formData.search}
                            placeholder="Search..."
                            oninput={handleSearchInput}
                            class="h-10 rounded-xl border-transparent bg-transparent pl-9 transition-all placeholder:text-zinc-600 hover:bg-white/5 focus:bg-white/10" />
                    </div>
                </div>

                <div class="mx-1 hidden h-6 w-px bg-white/10 md:block"></div>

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
                            class="h-9 border-0 bg-transparent text-zinc-400 hover:bg-white/5 data-value:text-white data-[state=open]:bg-white/10">
                            {selectedOptionLabels(formData.type, typeOptions, "Type")}
                        </Select.Trigger>
                        <Select.Content class="border-zinc-800 bg-zinc-900">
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
                            class="h-9 border-0 bg-transparent text-zinc-400 hover:bg-white/5 data-value:text-white data-[state=open]:bg-white/10">
                            {selectedOptionLabels(formData.states, stateOptions, "State")}
                        </Select.Trigger>
                        <Select.Content class="border-zinc-800 bg-zinc-900">
                            {#each stateOptions as option (option.value)}
                                <Select.Item value={option.value} label={option.label} />
                            {/each}
                        </Select.Content>
                    </Select.Root>
                </div>
                <!-- Hidden inputs for pagination -->
                <input type="hidden" name="page" value={formData.page} />
                <input type="hidden" name="limit" value={formData.limit} />
            </form>
        </header>

        <!-- Content Grid -->
        {#if liveTotalItems > 0}
            <div
                class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-6 2xl:grid-cols-7">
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
            <div class="flex justify-center pt-12 pb-24">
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
                                    class="border-white/10 hover:bg-white/10" />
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
                                            class="data-selected:bg-primary data-selected:text-primary-foreground border-transparent hover:bg-white/10">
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
                                    class="border-white/10 hover:bg-white/10" />
                            </Pagination.Item>
                        </Pagination.Content>
                    {/snippet}
                </Pagination.Root>
            </div>
        {:else}
            <div
                class="flex min-h-[50vh] flex-1 flex-col items-center justify-center space-y-4 text-center">
                <div
                    class="flex h-24 w-24 items-center justify-center rounded-full border border-white/5 bg-zinc-900/50">
                    <Search class="h-10 w-10 text-zinc-600" />
                </div>
                <div>
                    <h3 class="text-xl font-medium text-white">No items found</h3>
                    <p class="mx-auto mt-2 max-w-sm text-zinc-500">
                        We couldn't find anything matching your search. Try adjusting the filters or
                        search term.
                    </p>
                </div>
                <Button
                    variant="outline"
                    onclick={() => goto(resolve("library"))}
                    class="border-white/10 hover:bg-white/5">
                    Clear all filters
                </Button>
            </div>
        {/if}

        <!-- Floating Selection Bar -->
        {#if itemsStore.count > 0}
            <div
                transition:fly={{ y: 100, duration: 400, easing: cubicOut }}
                class="fixed bottom-8 left-1/2 z-50 flex -translate-x-1/2 items-center gap-2 rounded-3xl border border-white/10 bg-zinc-900/80 p-2 pl-4 shadow-2xl backdrop-blur-xl">
                <div class="mr-4 flex items-center gap-3">
                    <div
                        class="bg-primary/20 text-primary flex h-8 min-w-8 items-center justify-center rounded-xl px-2 text-sm font-bold">
                        {itemsStore.count.toLocaleString()}
                    </div>
                    <span class="text-sm font-medium text-zinc-300">Selected</span>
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
                </div>

                <div class="mx-1 h-8 w-px bg-white/10"></div>

                <div class="flex items-center gap-1">
                    {#snippet actionButton(
                        label: string,
                        icon: { component: Component },
                        onClick: () => unknown,
                        variant: "default" | "destructive" = "default"
                    )}
                        <Button
                            variant="ghost"
                            size="sm"
                            disabled={actionInProgress}
                            onclick={onClick}
                            class={cn(
                                "h-9 gap-2 rounded-xl px-3 transition-all",
                                variant === "destructive"
                                    ? "hover:bg-red-500/20 hover:text-red-400"
                                    : "hover:bg-white/10"
                            )}>
                            {#if actionInProgress}
                                <Loading2Circle class="h-3.5 w-3.5 animate-spin" />
                            {:else}
                                <icon.component class="h-3.5 w-3.5" />
                            {/if}
                            {label}
                        </Button>
                    {/snippet}

                    <!-- Actions, each shown only if the caller may do it -->
                    {#if canReset}
                        {@render actionButton("Reset", { component: ListChecks }, () => {
                            pendingAction = "reset";
                        })}
                    {/if}
                    {#if canRetry}
                        {@render actionButton("Retry", { component: Loading2Circle }, doRetry)}
                    {/if}
                    {#if canPause}
                        {@render actionButton("Pause", { component: Pause }, () => doPause(true))}
                        {@render actionButton("Resume", { component: Play }, () => doPause(false))}
                    {/if}
                    {#if canDelete}
                        {@render actionButton(
                            "Remove",
                            { component: Trash },
                            () => {
                                pendingAction = "remove";
                            },
                            "destructive"
                        )}
                    {/if}

                    <div class="mx-1 h-8 w-px bg-white/10"></div>

                    <Button
                        variant="ghost"
                        size="icon"
                        class="h-9 w-9 rounded-xl hover:bg-white/10"
                        onclick={() => itemsStore.clear()}>
                        <X class="h-4 w-4" />
                    </Button>
                </div>
            </div>
        {/if}
    </div>
</PageShell>

<AlertDialog.Root
    open={pendingAction !== null}
    onOpenChange={(isOpen) => {
        if (!isOpen && !actionInProgress) pendingAction = null;
    }}>
    <AlertDialog.Content>
        <AlertDialog.Header>
            <AlertDialog.Title>
                {pendingAction === "remove" ? "Remove" : "Reset"}
                {itemsStore.count.toLocaleString()}
                {itemsStore.count === 1 ? "item" : "items"}?
            </AlertDialog.Title>
            <AlertDialog.Description>
                {#if pendingAction === "remove"}
                    They are deleted from Riven, and would have to be requested again. This can't
                    be undone.
                {:else}
                    They go back to Indexed and are searched for again from scratch.
                {/if}
            </AlertDialog.Description>
        </AlertDialog.Header>
        <AlertDialog.Footer>
            <AlertDialog.Cancel disabled={actionInProgress}>Cancel</AlertDialog.Cancel>
            <AlertDialog.Action
                disabled={actionInProgress}
                class={pendingAction === "remove"
                    ? "bg-destructive text-destructive-foreground hover:bg-destructive/90"
                    : ""}
                onclick={(event: MouseEvent) => {
                    // Keep the dialog open until the action finishes.
                    event.preventDefault();
                    if (pendingAction === "remove") doRemove();
                    else doReset();
                }}>
                {pendingAction === "remove" ? "Remove" : "Reset"}
            </AlertDialog.Action>
        </AlertDialog.Footer>
    </AlertDialog.Content>
</AlertDialog.Root>

<style>
    .fill-mode-backwards {
        animation-fill-mode: backwards;
    }
</style>
