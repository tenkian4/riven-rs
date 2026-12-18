<script lang="ts">
    import { tick, onDestroy, untrack } from "svelte";
    import { page } from "$app/state";
    import type { PageProps } from "./$types";
    import { Input } from "#lib/components/ui/input/index.js";

    import ListItem from "#lib/components/list-item.svelte";
    import PortraitCardSkeleton from "#lib/components/media/portrait-card-skeleton.svelte";
    import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
    import ArrowUp from "@lucide/svelte/icons/arrow-up";
    import ArrowDown from "@lucide/svelte/icons/arrow-down";
    import Search from "@lucide/svelte/icons/search";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Checkbox } from "#lib/components/ui/checkbox/index.js";
    import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import * as Table from "#lib/components/ui/table/index.js";
    import PinQueuePanel from "#lib/components/pin/pin-queue-panel.svelte";
    import Hint from "#lib/components/hint.svelte";
    import StatusBadge from "#lib/components/media/status-badge.svelte";
    import ItemManualScrape from "#lib/components/media/riven/item-manual-scrape.svelte";
    import Diagnosis from "#lib/components/media/riven/diagnosis.svelte";
    import HealthCheck from "#lib/components/media/riven/health-check.svelte";
    import { itemMayHaveFiles } from "#lib/utils/item-health.js";
    import ListChecks from "@lucide/svelte/icons/list-checks";
    import LayoutGrid from "@lucide/svelte/icons/layout-grid";
    import List from "@lucide/svelte/icons/list";
    import Ellipsis from "@lucide/svelte/icons/ellipsis";
    import ExternalLink from "@lucide/svelte/icons/external-link";
    import Stethoscope from "@lucide/svelte/icons/stethoscope";
    import HeartPulse from "@lucide/svelte/icons/heart-pulse";
    import Ban from "@lucide/svelte/icons/ban";
    import Film from "@lucide/svelte/icons/film";
    import HardDrive from "@lucide/svelte/icons/hard-drive";
    import Loader2 from "@lucide/svelte/icons/loader-2";
    import MoveDiagonal2 from "@lucide/svelte/icons/move-diagonal-2";
    import Pin from "@lucide/svelte/icons/pin";
    import PinOff from "@lucide/svelte/icons/pin-off";
    import * as Select from "#lib/components/ui/select/index.js";
    import { ItemStore } from "#lib/stores/library-items.svelte.js";
    import { can } from "#lib/permissions.js";
    import { cn } from "#lib/utils.js";
    import SelectionBar from "#lib/components/selection-bar.svelte";
    import * as Pagination from "#lib/components/ui/pagination/index.js";
    import { toast } from "svelte-sonner";
    import { goto, invalidateAll } from "$app/navigation";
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
    import { getGridColumns, getLimitOptions } from "#lib/utils/library-pagination.js";
    import {
        formatLibraryAddedDate,
        formatLibraryReleaseDate,
        formatLibraryRowSubtitle,
        formatLibrarySourceProviders,
        formatLibraryTypeLabel,
        toggleLibraryColumnSort
    } from "#lib/utils/library-list.js";
    import { formatBytes } from "#lib/helpers.js";
    import { formatPinSpeedMbps, PinSpeedTracker } from "#lib/utils/pin-speed.js";
    import {
        fetchPinnedStorageSummary,
        pinMediaItems,
        unpinMediaItems,
        type PinnedStorageSummary
    } from "#lib/services/pin.js";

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
        { value: "released_desc", label: "Newest Released" },
        { value: "released_asc", label: "Oldest Released" },
        { value: "size_desc", label: "Largest Size" },
        { value: "size_asc", label: "Smallest Size" },
        { value: "title_asc", label: "Title (A–Z)" },
        { value: "title_desc", label: "Title (Z–A)" }
    ] as const;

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
    const canScrape = $derived(can(page.data.permissions, "SCRAPE_ITEMS"));
    const canPin = $derived(can(page.data.permissions, "MANAGE_SETTINGS"));
    const canSelect = $derived(canReset || canRetry || canPause || canDelete || canPin);

    const storageOptions = [
        { value: "all", label: "All Storage" },
        { value: "pinned", label: "Pinned" },
        { value: "virtual", label: "Virtual" }
    ] as const;

    let pinSummary = $state<PinnedStorageSummary | null>(null);
    let pinQueueDialogOpen = $state(false);
    let busyPinIds = $state<Set<number>>(new Set());

    const PIN_DIALOG_SIZE_KEY = "riven.pinQueue.dialogSize";
    const PIN_DIALOG_MIN_W = 540;
    const PIN_DIALOG_MIN_H = 340;
    let pinDialogSize = $state<{ w: number; h: number }>(loadPinDialogSize());

    function loadPinDialogSize(): { w: number; h: number } {
        if (typeof localStorage === "undefined") return { w: 780, h: 560 };
        try {
            const raw = localStorage.getItem(PIN_DIALOG_SIZE_KEY);
            if (raw) {
                const parsed = JSON.parse(raw) as { w?: number; h?: number };
                if (typeof parsed.w === "number" && typeof parsed.h === "number") {
                    return {
                        w: Math.max(PIN_DIALOG_MIN_W, parsed.w),
                        h: Math.max(PIN_DIALOG_MIN_H, parsed.h)
                    };
                }
            }
        } catch {
            // Ignore corrupt storage value.
        }
        return { w: 780, h: 560 };
    }

    function startPinDialogResize(event: PointerEvent) {
        event.preventDefault();
        const handle = event.currentTarget as HTMLElement;
        handle.setPointerCapture(event.pointerId);
        const startX = event.clientX;
        const startY = event.clientY;
        const start = { ...pinDialogSize };
        const clamp = (v: number, min: number, max: number) =>
            Math.min(Math.max(v, min), Math.max(min, max));

        const move = (e: PointerEvent) => {
            pinDialogSize = {
                w: clamp(start.w + 2 * (e.clientX - startX), PIN_DIALOG_MIN_W, window.innerWidth - 32),
                h: clamp(start.h + 2 * (e.clientY - startY), PIN_DIALOG_MIN_H, window.innerHeight - 32)
            };
        };
        const end = () => {
            handle.removeEventListener("pointermove", move);
            handle.removeEventListener("pointerup", end);
            handle.removeEventListener("pointercancel", end);
            try {
                localStorage.setItem(PIN_DIALOG_SIZE_KEY, JSON.stringify(pinDialogSize));
            } catch {
                // Storage unavailable.
            }
        };
        handle.addEventListener("pointermove", move);
        handle.addEventListener("pointerup", end);
        handle.addEventListener("pointercancel", end);
    }

    async function refreshPinSummary() {
        if (!canPin) return;
        try {
            pinSummary = await fetchPinnedStorageSummary();
        } catch {
            pinSummary = null;
        }
    }

    $effect(() => {
        if (canPin) {
            void refreshPinSummary();
        }
    });

    const hasActivePins = $derived(
        canPin && liveItems.some((item) => item.pinState === "pinning")
    );
    const pinSpeedTracker = new PinSpeedTracker();
    let pinSpeeds = $state<Record<number, number | null>>({});

    $effect(() => {
        const activeIds = new Set<number | string>();
        const nextSpeeds: Record<number, number | null> = {};
        for (const item of liveItems) {
            if (item.pinState === "pinning") {
                activeIds.add(item.rivenId);
                nextSpeeds[item.rivenId] = pinSpeedTracker.observe(item.rivenId, item.pinnedBytes);
            }
        }
        pinSpeedTracker.prune(activeIds);
        pinSpeeds = nextSpeeds;
    });

    $effect(() => {
        if (!hasActivePins) return;
        const timer = setInterval(() => {
            void Promise.all([refreshLiveLibrary(), refreshPinSummary()]);
        }, 3000);
        return () => clearInterval(timer);
    });

    async function toggleRowPin(e: MouseEvent, item: LibraryItem) {
        e.stopPropagation();
        if (busyPinIds.has(item.rivenId)) return;
        const nextBusy = new Set(busyPinIds);
        nextBusy.add(item.rivenId);
        busyPinIds = nextBusy;
        try {
            const isPinnedOrActive =
                item.pinState === "pinned" ||
                item.pinState === "partial" ||
                item.pinState === "pinning";
            if (isPinnedOrActive) {
                const res = await unpinMediaItems([item.rivenId]);
                toast.success(
                    `Unpinned ${res.affectedCount} ${res.affectedCount === 1 ? "file" : "files"}`
                );
            } else {
                const res = await pinMediaItems([item.rivenId]);
                toast.success(
                    res.affectedCount > 0
                        ? `Queued ${res.affectedCount} ${res.affectedCount === 1 ? "file" : "files"} to pin`
                        : "Already pinned or no downloaded files"
                );
            }
            await Promise.all([refreshLiveLibrary(), refreshPinSummary()]);
        } catch (err) {
            toast.error(err instanceof Error ? err.message : "Pin action failed");
        } finally {
            const after = new Set(busyPinIds);
            after.delete(item.rivenId);
            busyPinIds = after;
        }
    }

    type LibraryView = "grid" | "list";
    const VIEW_KEY = "riven.library.view";
    let view = $state<LibraryView>(loadView());

    function loadView(): LibraryView {
        if (typeof localStorage === "undefined") return "grid";
        return localStorage.getItem(VIEW_KEY) === "list" ? "list" : "grid";
    }

    function setView(next: LibraryView) {
        view = next;
        try {
            localStorage.setItem(VIEW_KEY, next);
        } catch {
            // Storage unavailable: the choice just won't persist.
        }
    }

    let scrapeTarget = $state<LibraryItem | null>(null);
    let scrapeOpen = $state(false);
    let diagnosisTarget = $state<{
        itemId: number;
        itemState: string;
        title: string;
    } | null>(null);
    let diagnosisOpen = $state(false);
    let healthCheckTarget = $state<{
        itemId: number;
        title: string;
    } | null>(null);
    let healthCheckOpen = $state(false);

    function itemHref(item: LibraryItem): string | null {
        if (!item.id || (item.mediaType !== "movie" && item.mediaType !== "tv")) return null;
        const params: string[] = [];
        if (item.indexer === "tvdb") params.push("indexer=tvdb");
        if (item.detailsQuery) params.push(item.detailsQuery);
        const base = resolve("/(protected)/details/media/[id]/[mediaType]", {
            id: String(item.id),
            mediaType: item.mediaType
        });
        return params.length ? `${base}?${params.join("&")}` : base;
    }

    async function setSortAndSearch(nextSort: string) {
        formData.sort = nextSort;
        await tick();
        search();
    }

    function openBlacklist(itemId: number, title: string) {
        const params = new URLSearchParams({ item: String(itemId), title });
        void goto(`${resolve("/(protected)/blacklist")}?${params}`);
    }

    function handleRowClick(e: MouseEvent, item: LibraryItem) {
        const target = e.target as HTMLElement | null;
        if (target?.closest('button, a, [role="checkbox"], [role="menuitem"]')) return;
        if (canSelect && item.rivenId != null) {
            itemsStore.toggle(item.rivenId);
        } else {
            const href = itemHref(item);
            if (href) void goto(href);
        }
    }

    function handleRowKeydown(e: KeyboardEvent, item: LibraryItem) {
        if (e.key !== "Enter" && e.key !== " ") return;
        const target = e.target as HTMLElement | null;
        if (target?.closest('button, a, [role="checkbox"], [role="menuitem"]')) return;
        e.preventDefault();
        if (canSelect && item.rivenId != null) {
            itemsStore.toggle(item.rivenId);
        } else {
            const href = itemHref(item);
            if (href) void goto(href);
        }
    }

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

        if (formData.pinFilter && formData.pinFilter !== "all") {
            url.searchParams.set("storage", formData.pinFilter);
        } else {
            url.searchParams.delete("storage");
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
                if (canPin) void refreshPinSummary();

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
        return subscribeToRivenMediaEvents(() => {
            void Promise.all([refreshLiveLibrary(), refreshPinSummary()]);
        });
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

                <!-- Filters: clean 2-column grid on mobile, inline row on desktop -->
                <div class="grid w-full grid-cols-2 gap-1.5 md:contents">
                    <div class="min-w-0 md:min-w-25">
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
                                class="border-border/60 bg-background/50 text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 w-full rounded-lg border md:w-auto md:border-0 md:bg-transparent">
                                {selectedOptionLabels(formData.type, typeOptions, "Type")}
                            </Select.Trigger>
                            <Select.Content>
                                {#each typeOptions as option (option.value)}
                                    <Select.Item value={option.value} label={option.label} />
                                {/each}
                            </Select.Content>
                        </Select.Root>
                    </div>

                    <div class="min-w-0 md:min-w-25">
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
                                class="border-border/60 bg-background/50 text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 w-full rounded-lg border md:w-auto md:border-0 md:bg-transparent">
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
                    <div class="min-w-0 md:min-w-36">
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
                                class="border-border/60 bg-background/50 text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 w-full gap-1.5 rounded-lg border md:w-auto md:border-0 md:bg-transparent">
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

                    {#if canPin}
                        <!-- Storage filter (Admin only) -->
                        <div class="min-w-0 md:min-w-28">
                            <Select.Root
                                type="single"
                                value={formData.pinFilter}
                                onValueChange={async (val) => {
                                    formData.pinFilter =
                                        val === "pinned" || val === "virtual" ? val : "all";
                                    await tick();
                                    search();
                                }}>
                                <Select.Trigger
                                    aria-label="Storage filter"
                                    class="border-border/60 bg-background/50 text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 w-full gap-1.5 rounded-lg border md:w-auto md:border-0 md:bg-transparent">
                                    <HardDrive class="size-3.5 shrink-0" />
                                    <span class="truncate">
                                        {storageOptions.find((o) => o.value === formData.pinFilter)
                                            ?.label ?? "All Storage"}
                                    </span>
                                </Select.Trigger>
                                <Select.Content>
                                    {#each storageOptions as option (option.value)}
                                        <Select.Item value={option.value} label={option.label} />
                                    {/each}
                                </Select.Content>
                            </Select.Root>
                        </div>
                    {/if}

                    <!-- Per page + Grid/List switcher on a tidy single row on mobile -->
                    <div class="col-span-2 flex items-center justify-between gap-2 pt-0.5 md:contents">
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
                                    class="border-border/60 bg-background/50 text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 rounded-lg border tabular-nums md:border-0 md:bg-transparent">
                                    {formData.limit} / page
                                </Select.Trigger>
                                <Select.Content>
                                    {#each limitOptions as option (option.value)}
                                        <Select.Item
                                            value={String(option.value)}
                                            label={view === "grid"
                                                ? `${option.value} / page (${option.rows} ${
                                                      option.rows === 1 ? "row" : "rows"
                                                  })`
                                                : `${option.value} / page`} />
                                    {/each}
                                </Select.Content>
                            </Select.Root>
                        </div>

                        <div class="bg-border mx-1 hidden h-6 w-px md:block"></div>

                        <!-- Grid / List View Switcher -->
                        <div class="bg-muted/40 inline-flex shrink-0 rounded-md border p-0.5">
                            <Hint label="Grid view — posters">
                                <button
                                    type="button"
                                    aria-pressed={view === "grid"}
                                    aria-label="Grid view"
                                    onclick={() => setView("grid")}
                                    class={cn(
                                        "rounded px-2 py-1.5 transition-colors",
                                        view === "grid"
                                            ? "bg-background text-foreground shadow-sm"
                                            : "text-muted-foreground hover:text-foreground"
                                    )}>
                                    <LayoutGrid class="h-4 w-4" />
                                </button>
                            </Hint>
                            <Hint label="List view — table with details">
                                <button
                                    type="button"
                                    aria-pressed={view === "list"}
                                    aria-label="List view"
                                    onclick={() => setView("list")}
                                    class={cn(
                                        "rounded px-2 py-1.5 transition-colors",
                                        view === "list"
                                            ? "bg-background text-foreground shadow-sm"
                                            : "text-muted-foreground hover:text-foreground"
                                    )}>
                                    <List class="h-4 w-4" />
                                </button>
                            </Hint>
                        </div>
                    </div>
                </div>

                <!-- Hidden inputs for pagination -->
                <input type="hidden" name="page" value={formData.page} />
                <input type="hidden" name="limit" value={formData.limit} />
                <input type="hidden" name="sort" value={formData.sort} />
            </form>
        </header>

        {#snippet sortHeader(
            label: string,
            ascKey: string,
            descKey: string,
            defaultOrder: "asc" | "desc" = "desc",
            alignRight = false
        )}
            {@const isAsc = formData.sort === ascKey}
            {@const isDesc = formData.sort === descKey}
            <button
                type="button"
                onclick={() =>
                    void setSortAndSearch(
                        toggleLibraryColumnSort(formData.sort, ascKey, descKey, defaultOrder)
                    )}
                class={cn(
                    "hover:text-foreground inline-flex items-center gap-1 transition-colors",
                    alignRight && "ml-auto",
                    (isAsc || isDesc) && "text-primary font-semibold"
                )}>
                <span>{label}</span>
                {#if isAsc}
                    <ArrowUp class="size-3.5 shrink-0" />
                {:else if isDesc}
                    <ArrowDown class="size-3.5 shrink-0" />
                {:else}
                    <ArrowUpDown class="size-3 shrink-0 opacity-50" />
                {/if}
            </button>
        {/snippet}

        {#snippet itemActionsMenu(item: LibraryItem)}
            {@const href = itemHref(item)}
            {@const showScrape =
                canScrape &&
                item.id != null &&
                (item.mediaType === "movie" || item.mediaType === "tv")}
            {@const showDiagnosis = canRetry && item.state.toLowerCase() !== "completed"}
            {@const showHealthCheck =
                canScrape && itemMayHaveFiles(item.state, item.fileSizeBytes)}
            {@const showBlacklist = canDelete}
            {#if href || showScrape || showDiagnosis || showHealthCheck || showBlacklist}
                <DropdownMenu.Root>
                    <DropdownMenu.Trigger>
                        {#snippet child({ props })}
                            <Button
                                {...props}
                                variant="ghost"
                                size="icon-sm"
                                aria-label="Actions for {item.title}"
                                class="text-muted-foreground hover:text-foreground h-8 w-8">
                                <Ellipsis class="h-4 w-4" />
                            </Button>
                        {/snippet}
                    </DropdownMenu.Trigger>
                    <DropdownMenu.Content align="end" class="w-48">
                        {#if href}
                            <DropdownMenu.Item onclick={() => void goto(href)}>
                                <ExternalLink class="mr-2 h-4 w-4" />
                                Open Details
                            </DropdownMenu.Item>
                        {/if}
                        {#if showScrape}
                            <DropdownMenu.Item
                                onclick={() => {
                                    scrapeTarget = item;
                                    scrapeOpen = true;
                                }}>
                                <Search class="mr-2 h-4 w-4" />
                                Manual Scrape
                            </DropdownMenu.Item>
                        {/if}
                        {#if showDiagnosis}
                            <DropdownMenu.Item
                                onclick={() => {
                                    diagnosisTarget = {
                                        itemId: item.rivenId,
                                        itemState: item.state,
                                        title: item.title
                                    };
                                    diagnosisOpen = true;
                                }}>
                                <Stethoscope class="mr-2 h-4 w-4" />
                                Diagnosis
                            </DropdownMenu.Item>
                        {/if}
                        {#if showHealthCheck}
                            <DropdownMenu.Item
                                onclick={() => {
                                    healthCheckTarget = {
                                        itemId: item.rivenId,
                                        title: item.title
                                    };
                                    healthCheckOpen = true;
                                }}>
                                <HeartPulse class="mr-2 h-4 w-4" />
                                Check Health
                            </DropdownMenu.Item>
                        {/if}
                        {#if showBlacklist}
                            <DropdownMenu.Item
                                onclick={() => openBlacklist(item.rivenId, item.title)}>
                                <Ban class="mr-2 h-4 w-4" />
                                Manage Blacklist
                            </DropdownMenu.Item>
                        {/if}
                    </DropdownMenu.Content>
                </DropdownMenu.Root>
            {/if}
        {/snippet}

        <!-- Admin Pinned Storage & Pin Queue bar (shown in both Grid and List views) -->
        {#if canPin && pinSummary}
            <div
                class="bg-card/60 border-border mb-3 flex items-center justify-between gap-2 rounded-xl border px-3 py-2 text-xs sm:px-3.5">
                <div class="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-0.5">
                    <HardDrive class="text-primary h-3.5 w-3.5 shrink-0" />
                    <span class="truncate">
                        <strong class="text-foreground">
                            {formatBytes(pinSummary.pinnedBytes)}
                        </strong>
                        / {formatBytes(pinSummary.maxPinBytes)} pinned
                        <span class="text-muted-foreground hidden sm:inline">
                            ({pinSummary.fileCount}
                            {pinSummary.fileCount === 1 ? "file" : "files"})
                        </span>
                    </span>
                    <span class="text-muted-foreground hidden md:inline">
                        · {formatBytes(pinSummary.diskFreeBytes)} free on
                        <code>{pinSummary.pinDir}</code>
                    </span>
                </div>
                <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onclick={() => (pinQueueDialogOpen = true)}
                    class="h-7 shrink-0 gap-1.5 px-2.5 text-xs">
                    <HardDrive class="h-3 w-3" />
                    Pin Queue
                </Button>
            </div>
        {/if}

        <!-- Content Grid / List -->
        {#if loading && liveItems.length === 0}
            {#if view === "list"}
                <div class="divide-y rounded-lg border">
                    {#each { length: 8 }, _i}
                        <div class="flex items-center gap-4 px-4 py-3">
                            <div class="bg-muted h-11 w-7.5 shrink-0 animate-pulse rounded"></div>
                            <div class="flex-1 space-y-2">
                                <div class="bg-muted h-4 w-48 animate-pulse rounded"></div>
                                <div class="bg-muted h-3 w-32 animate-pulse rounded"></div>
                            </div>
                            <div class="bg-muted hidden h-5 w-20 animate-pulse rounded-full md:block">
                            </div>
                        </div>
                    {/each}
                </div>
            {:else}
                <div
                    class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-7 2xl:grid-cols-9">
                    {#each { length: gridColumns * 2 }, i}
                        <div class="aspect-2/3 w-full">
                            <PortraitCardSkeleton />
                        </div>
                    {/each}
                </div>
            {/if}
        {:else if liveTotalItems > 0}
            {#if view === "grid"}
                <div
                    class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-7 2xl:grid-cols-9">
                    {#each liveItems as item, i (item.rivenId)}
                        {@const cardPinPct =
                            item.pinState === "pinning" &&
                            item.fileSizeBytes &&
                            item.fileSizeBytes > 0
                                ? Math.min(
                                      99,
                                      Math.round((item.pinnedBytes / item.fileSizeBytes) * 100)
                                  )
                                : null}
                        {@const cardPinSpeed = formatPinSpeedMbps(pinSpeeds[item.rivenId])}
                        <div
                            class="animate-in fade-in slide-in-from-bottom-4 fill-mode-backwards relative duration-700"
                            style="animation-delay: {i * 30}ms">
                            <ListItem
                                data={item}
                                indexer={item.indexer}
                                type={item.type}
                                isSelectable={canSelect}
                                selectStore={itemsStore}
                                class="aspect-2/3 w-full" />
                            {#if canPin && item.pinState !== "unpinned"}
                                <div
                                    title={item.pinState === "pinning"
                                        ? `${formatBytes(item.pinnedBytes)} / ${formatBytes(item.fileSizeBytes)}${cardPinSpeed ? ` · ${cardPinSpeed}` : ""}`
                                        : item.pinState === "partial"
                                          ? `${item.pinnedCount} of ${item.mediaEntryCount} files pinned`
                                          : "Pinned to local disk"}
                                    class="pointer-events-none absolute top-2 z-20 inline-flex items-center gap-1 rounded-full border border-primary/50 bg-background/80 px-2 py-0.5 font-mono text-[10px] font-semibold text-primary shadow-sm backdrop-blur-md {canSelect
                                        ? 'left-9'
                                        : 'left-2'}">
                                    {#if item.pinState === "pinning"}
                                        <Loader2 class="h-2.5 w-2.5 animate-spin" />
                                        {cardPinPct != null ? `${cardPinPct}%` : "Pinning"}
                                    {:else if item.pinState === "partial"}
                                        <Pin class="h-2.5 w-2.5" />
                                        {item.pinnedCount}/{item.mediaEntryCount}
                                    {:else}
                                        <Pin class="h-2.5 w-2.5 fill-current" />
                                        Pinned
                                    {/if}
                                </div>
                            {/if}
                        </div>
                    {/each}
                </div>
            {:else}
                <!-- Desktop table view (matches Episode List View pattern) -->
                <div class="hidden overflow-x-auto rounded-lg border md:block">
                    <Table.Root>
                        <Table.Header>
                            <Table.Row>
                                {#if canSelect}
                                    <Table.Head class="w-8 px-2">
                                        <Checkbox
                                            aria-label="Select every item on this page"
                                            checked={pageSelected}
                                            disabled={pageIds.length === 0}
                                            onCheckedChange={togglePage} />
                                    </Table.Head>
                                {/if}
                                <Table.Head>
                                    {@render sortHeader("Title", "title_asc", "title_desc", "asc")}
                                </Table.Head>
                                <Table.Head class="whitespace-nowrap">Type</Table.Head>
                                <Table.Head class="whitespace-nowrap">
                                    {@render sortHeader(
                                        "Released",
                                        "released_asc",
                                        "released_desc",
                                        "desc"
                                    )}
                                </Table.Head>
                                <Table.Head class="whitespace-nowrap">
                                    {@render sortHeader("Added", "date_asc", "date_desc", "desc")}
                                </Table.Head>
                                <Table.Head class="text-right whitespace-nowrap">
                                    {@render sortHeader(
                                        "Size",
                                        "size_asc",
                                        "size_desc",
                                        "desc",
                                        true
                                    )}
                                </Table.Head>
                                <Table.Head>Status</Table.Head>
                                <Table.Head class="whitespace-nowrap">Source</Table.Head>
                                {#if canPin}
                                    <Table.Head class="whitespace-nowrap">Storage</Table.Head>
                                {/if}
                                <Table.Head class="hidden lg:table-cell">Added by</Table.Head>
                                <Table.Head class="px-2 text-right md:px-4">Actions</Table.Head>
                            </Table.Row>
                        </Table.Header>
                        <Table.Body>
                            {#each liveItems as item (item.rivenId)}
                                {@const href = itemHref(item)}
                                {@const subtitle = formatLibraryRowSubtitle({
                                    rawType: item.rawType,
                                    indexer: item.indexer,
                                    externalId: item.id,
                                    year: item.year,
                                    airedAt: item.airedAt,
                                    network: item.network,
                                    seasonNumber: item.seasonNumber,
                                    episodeNumber: item.episodeNumber,
                                    showTitle: item.showTitle
                                })}
                                <Table.Row
                                    data-state={itemsStore.has(item.rivenId)
                                        ? "selected"
                                        : undefined}
                                    onclick={(e) => handleRowClick(e, item)}
                                    onkeydown={(e) => handleRowKeydown(e, item)}
                                    class="data-[state=selected]:bg-primary/10 cursor-pointer transition-colors select-none">
                                    {#if canSelect}
                                        <Table.Cell class="w-8 px-2">
                                            <Checkbox
                                                aria-label="Select {item.title}"
                                                checked={itemsStore.has(item.rivenId)}
                                                onCheckedChange={() =>
                                                    itemsStore.toggle(item.rivenId)} />
                                        </Table.Cell>
                                    {/if}
                                    <Table.Cell class="max-w-96 min-w-56">
                                        <div class="flex items-center gap-3">
                                            {#if item.posterPath}
                                                <img
                                                    src={item.posterPath}
                                                    alt={item.title}
                                                    loading="lazy"
                                                    class="border-border/60 bg-muted h-11 w-7.5 shrink-0 rounded border object-cover" />
                                            {:else}
                                                <div
                                                    class="border-border/60 bg-muted text-muted-foreground flex h-11 w-7.5 shrink-0 items-center justify-center rounded border">
                                                    <Film class="h-3.5 w-3.5" />
                                                </div>
                                            {/if}
                                            <div class="min-w-0">
                                                {#if href}
                                                    <a
                                                        {href}
                                                        class="text-foreground hover:text-primary block truncate font-medium hover:underline">
                                                        {item.title}
                                                    </a>
                                                {:else}
                                                    <span class="block truncate font-medium">
                                                        {item.title}
                                                    </span>
                                                {/if}
                                                {#if subtitle}
                                                    <span
                                                        class="text-muted-foreground block truncate font-mono text-xs">
                                                        {subtitle}
                                                    </span>
                                                {/if}
                                            </div>
                                        </div>
                                    </Table.Cell>
                                    <Table.Cell class="whitespace-nowrap">
                                        <Badge variant="secondary" class="font-mono text-xs">
                                            {formatLibraryTypeLabel(item.rawType)}
                                        </Badge>
                                    </Table.Cell>
                                    <Table.Cell
                                        class="text-muted-foreground font-mono text-xs whitespace-nowrap">
                                        {formatLibraryReleaseDate(item.airedAt, item.year)}
                                    </Table.Cell>
                                    <Table.Cell
                                        class="text-muted-foreground font-mono text-xs whitespace-nowrap"
                                        title={item.createdAt}>
                                        {formatLibraryAddedDate(item.createdAt)}
                                    </Table.Cell>
                                    <Table.Cell
                                        class="text-muted-foreground text-right font-mono text-xs whitespace-nowrap">
                                        {item.fileSizeBytes != null
                                            ? formatBytes(item.fileSizeBytes)
                                            : "—"}
                                    </Table.Cell>
                                    <Table.Cell>
                                        <StatusBadge state={item.state} />
                                    </Table.Cell>
                                    <Table.Cell class="whitespace-nowrap">
                                        {@const sources = formatLibrarySourceProviders(
                                            item.sourceProviders
                                        )}
                                        {#if sources.length > 0}
                                            <div class="flex flex-wrap gap-1">
                                                {#each sources as src (src)}
                                                    <Badge
                                                        variant="outline"
                                                        class="font-mono text-[11px]">
                                                        {src}
                                                    </Badge>
                                                {/each}
                                            </div>
                                        {:else}
                                            <span class="text-muted-foreground text-xs">—</span>
                                        {/if}
                                    </Table.Cell>
                                    {#if canPin}
                                        <Table.Cell class="whitespace-nowrap">
                                            {@const rowBusy = busyPinIds.has(item.rivenId)}
                                            {#if item.mediaEntryCount === 0}
                                                <span class="text-muted-foreground text-xs">—</span>
                                            {:else}
                                                <div class="flex items-center gap-1.5">
                                                    {#if item.pinState === "pinned"}
                                                        <Badge
                                                            variant="secondary"
                                                            class="border-primary/40 bg-primary/15 text-primary gap-1 border text-[11px]">
                                                            <Pin class="h-3 w-3 fill-current" />
                                                            Pinned
                                                        </Badge>
                                                    {:else if item.pinState === "pinning"}
                                                        {@const pinPct =
                                                            item.fileSizeBytes &&
                                                            item.fileSizeBytes > 0
                                                                ? Math.min(
                                                                      99,
                                                                      Math.round(
                                                                          (item.pinnedBytes /
                                                                              item.fileSizeBytes) *
                                                                              100
                                                                      )
                                                                  )
                                                                : null}
                                                        {@const pinSpeed = formatPinSpeedMbps(
                                                            pinSpeeds[item.rivenId]
                                                        )}
                                                        <Badge
                                                            variant="secondary"
                                                            title={item.fileSizeBytes
                                                                ? `${formatBytes(item.pinnedBytes)} / ${formatBytes(item.fileSizeBytes)}${pinSpeed ? ` · ${pinSpeed}` : ""}`
                                                                : "Pinning to local disk"}
                                                            class="border-primary/40 text-primary gap-1 border font-mono text-[11px]">
                                                            <Loader2 class="h-3 w-3 animate-spin" />
                                                            {pinPct != null
                                                                ? `Pinning ${pinPct}%`
                                                                : "Pinning"}{#if pinSpeed}
                                                                · {pinSpeed}{/if}
                                                        </Badge>
                                                    {:else if item.pinState === "partial"}
                                                        <Badge
                                                            variant="secondary"
                                                            class="border-primary/30 text-primary gap-1 border text-[11px]">
                                                            <Pin class="h-3 w-3" />
                                                            {item.pinnedCount}/{item.mediaEntryCount}
                                                        </Badge>
                                                    {:else}
                                                        <span class="text-muted-foreground text-xs">
                                                            Virtual
                                                        </span>
                                                    {/if}
                                                    <Button
                                                        type="button"
                                                        variant="ghost"
                                                        size="icon"
                                                        disabled={rowBusy}
                                                        aria-label={item.pinState === "unpinned"
                                                            ? `Pin ${item.title}`
                                                            : `Unpin ${item.title}`}
                                                        title={item.pinState === "unpinned"
                                                            ? "Pin to local disk"
                                                            : "Unpin (return to virtual)"}
                                                        onclick={(e) => toggleRowPin(e, item)}
                                                        class="text-muted-foreground hover:text-foreground h-6 w-6">
                                                        {#if rowBusy}
                                                            <Loader2 class="h-3 w-3 animate-spin" />
                                                        {:else if item.pinState === "unpinned"}
                                                            <Pin class="h-3 w-3" />
                                                        {:else}
                                                            <PinOff class="h-3 w-3" />
                                                        {/if}
                                                    </Button>
                                                </div>
                                            {/if}
                                        </Table.Cell>
                                    {/if}
                                    <Table.Cell class="text-muted-foreground hidden text-xs lg:table-cell">
                                        {item.addedBy ?? "—"}
                                    </Table.Cell>
                                    <Table.Cell class="px-2 text-right md:px-4">
                                        {@render itemActionsMenu(item)}
                                    </Table.Cell>
                                </Table.Row>
                            {/each}
                        </Table.Body>
                    </Table.Root>
                </div>

                <!-- Mobile stacked card list (zero horizontal scroll) -->
                <ul class="divide-y rounded-lg border md:hidden">
                    {#each liveItems as item (item.rivenId)}
                        {@const href = itemHref(item)}
                        <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
                        <li
                            data-state={itemsStore.has(item.rivenId) ? "selected" : undefined}
                            onclick={(e) => handleRowClick(e, item)}
                            onkeydown={(e) => handleRowKeydown(e, item)}
                            class="data-[state=selected]:bg-primary/10 cursor-pointer p-3 transition-colors select-none">
                            <div class="flex items-start gap-3">
                                {#if canSelect}
                                    <Checkbox
                                        class="mt-0.5"
                                        aria-label="Select {item.title}"
                                        checked={itemsStore.has(item.rivenId)}
                                        onCheckedChange={() => itemsStore.toggle(item.rivenId)} />
                                {/if}
                                {#if item.posterPath}
                                    <img
                                        src={item.posterPath}
                                        alt={item.title}
                                        loading="lazy"
                                        class="border-border/60 bg-muted h-12 w-8 shrink-0 rounded border object-cover" />
                                {:else}
                                    <div
                                        class="border-border/60 bg-muted text-muted-foreground flex h-12 w-8 shrink-0 items-center justify-center rounded border">
                                        <Film class="h-3.5 w-3.5" />
                                    </div>
                                {/if}
                                <div class="flex min-w-0 flex-1 flex-col gap-2">
                                    <div class="flex w-full min-w-0 items-start gap-2 text-left">
                                        <div class="min-w-0 flex-1">
                                            {#if href}
                                                <a
                                                    {href}
                                                    class="text-foreground hover:text-primary block text-sm font-medium break-words hover:underline">
                                                    {item.title}
                                                </a>
                                            {:else}
                                                <span class="block text-sm font-medium break-words">
                                                    {item.title}
                                                </span>
                                            {/if}
                                            <span
                                                class="text-muted-foreground mt-0.5 block font-mono text-xs">
                                                {formatLibraryTypeLabel(item.rawType)} · {formatLibraryReleaseDate(
                                                    item.airedAt,
                                                    item.year
                                                )}
                                            </span>
                                        </div>
                                        <div class="shrink-0">
                                            {@render itemActionsMenu(item)}
                                        </div>
                                    </div>
                                    <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
                                        <StatusBadge state={item.state} />
                                        {#each formatLibrarySourceProviders(item.sourceProviders) as src (src)}
                                            <Badge variant="outline" class="font-mono text-[10px]">
                                                {src}
                                            </Badge>
                                        {/each}
                                        {#if canPin && item.pinState !== "unpinned"}
                                            <Badge
                                                variant="secondary"
                                                class="border-primary/40 bg-primary/15 text-primary gap-1 border font-mono text-[10px]">
                                                {#if item.pinState === "pinning"}
                                                    <Loader2 class="h-2.5 w-2.5 animate-spin" />
                                                    Pinning
                                                {:else if item.pinState === "partial"}
                                                    <Pin class="h-2.5 w-2.5" />
                                                    {item.pinnedCount}/{item.mediaEntryCount}
                                                {:else}
                                                    <Pin class="h-2.5 w-2.5 fill-current" />
                                                    Pinned
                                                {/if}
                                            </Badge>
                                        {/if}
                                        {#if item.fileSizeBytes != null}
                                            <span class="text-muted-foreground font-mono text-xs">
                                                {formatBytes(item.fileSizeBytes)}
                                            </span>
                                        {/if}
                                        <span
                                            class="text-muted-foreground font-mono text-xs"
                                            title={item.createdAt}>
                                            Added {formatLibraryAddedDate(item.createdAt)}
                                        </span>
                                        {#if item.addedBy}
                                            <span class="text-muted-foreground text-xs">
                                                by {item.addedBy}
                                            </span>
                                        {/if}
                                    </div>
                                </div>
                            </div>
                        </li>
                    {/each}
                </ul>
            {/if}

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
                                            }}>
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

        <SelectionBar
            store={itemsStore}
            onDone={() => Promise.all([refreshLiveLibrary(), refreshPinSummary()])}>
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

        {#if canPin}
            <Dialog.Root bind:open={pinQueueDialogOpen}>
                <Dialog.Content
                    style="width: min({pinDialogSize.w}px, calc(100vw - 1rem)); max-width: calc(100vw - 1rem); height: min({pinDialogSize.h}px, calc(100vh - 1.5rem)); max-height: calc(100vh - 1.5rem);"
                    class="flex flex-col overflow-hidden p-3.5 sm:p-5">
                    <div class="min-h-0 flex-1 overflow-y-auto pr-1">
                        <PinQueuePanel
                            compact
                            onChanged={() =>
                                Promise.all([refreshLiveLibrary(), refreshPinSummary()])} />
                    </div>
                    <button
                        type="button"
                        aria-label="Resize Pin Queue window"
                        title="Drag to resize"
                        onpointerdown={startPinDialogResize}
                        class="text-muted-foreground/60 hover:text-foreground absolute right-1.5 bottom-1.5 hidden cursor-nwse-resize p-1 md:block">
                        <MoveDiagonal2 class="h-4 w-4" />
                    </button>
                </Dialog.Content>
            </Dialog.Root>
        {/if}

        {#if scrapeTarget && scrapeTarget.id != null && (scrapeTarget.mediaType === "movie" || scrapeTarget.mediaType === "tv")}
            <ItemManualScrape
                hideTrigger
                bind:open={scrapeOpen}
                title={scrapeTarget.title}
                itemId={String(
                    scrapeTarget.rawType === "season" || scrapeTarget.rawType === "episode"
                        ? (scrapeTarget.showId ?? scrapeTarget.rivenId)
                        : scrapeTarget.rivenId
                )}
                externalId={String(scrapeTarget.id)}
                mediaType={scrapeTarget.mediaType}
                seasonNumber={scrapeTarget.seasonNumber}
                episodeNumber={scrapeTarget.episodeNumber} />
        {/if}

        {#if diagnosisTarget}
            <Diagnosis
                hideTrigger
                bind:open={diagnosisOpen}
                itemId={diagnosisTarget.itemId}
                itemState={diagnosisTarget.itemState}
                title={diagnosisTarget.title}
                onChanged={() => void invalidateAll()} />
        {/if}

        {#if healthCheckTarget}
            <HealthCheck
                hideTrigger
                alwaysShow
                bind:open={healthCheckOpen}
                itemId={healthCheckTarget.itemId}
                title={healthCheckTarget.title}
                onChanged={() => void invalidateAll()} />
        {/if}
    </div>
</PageShell>

<style>
    .fill-mode-backwards {
        animation-fill-mode: backwards;
    }
</style>
