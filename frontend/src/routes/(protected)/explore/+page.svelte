<script module lang="ts">
    import type { TmdbListItem } from "#lib/gql/schema.js";
    import { ExploreSnapshotMemoryCache } from "#lib/utils/explore-discover.js";

    const exploreSnapshotCache = new ExploreSnapshotMemoryCache<TmdbListItem>(8);
</script>

<script lang="ts">
    import { onDestroy, tick } from "svelte";
    import type { Attachment } from "svelte/attachments";
    import { afterNavigate, goto, snapshot } from "$app/navigation";
    import { resolve } from "$app/paths";
    import AnimatedToggle from "#lib/components/animated-toggle.svelte";
    import ListItem from "#lib/components/list-item.svelte";
    import PortraitCardSkeleton from "#lib/components/media/portrait-card-skeleton.svelte";
    import PageShell from "#lib/components/page-shell.svelte";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import * as Select from "#lib/components/ui/select/index.js";
    import { parseSearchQuery } from "#lib/search-parser.js";
    import { getSearchStore } from "#lib/services/search-store.svelte.js";
    import { peekLibraryStatus } from "#lib/stores/library-status.svelte.js";
    import { cn } from "#lib/utils.js";
    import * as dateUtils from "#lib/utils/date.js";
    import {
        applyPresetToState,
        buildDiscoverFilterParams,
        DEFAULT_EXPLORE_STATE,
        EXPLORE_PRESETS,
        EXPLORE_SORT_OPTIONS,
        filterExploreItems,
        getActiveExploreChips,
        getGenreOptions,
        POPULAR_EXPLORE_STUDIOS,
        RATING_FLOOR_OPTIONS,
        YEAR_WINDOW_OPTIONS,
        type ExploreActiveChip,
        type ExploreDiscoverState,
        type ExploreHistorySnapshot,
        type ExploreMediaType,
        type ExplorePresetId,
        type ExploreRatingFloor,
        type ExploreStudioOption,
        type ExploreYearWindow
    } from "#lib/utils/explore-discover.js";
    import { LANGUAGE_OPTIONS } from "#lib/utils/tmdb-filters.js";
    import ArrowUpDown from "@lucide/svelte/icons/arrow-up-down";
    import Building2 from "@lucide/svelte/icons/building-2";
    import ExternalLink from "@lucide/svelte/icons/external-link";
    import EyeOff from "@lucide/svelte/icons/eye-off";
    import SearchIcon from "@lucide/svelte/icons/search";
    import Sparkles from "@lucide/svelte/icons/sparkles";
    import X from "@lucide/svelte/icons/x";
    import { scale } from "svelte/transition";
    import type { PageData } from "./$types";

    let { data }: { data: PageData } = $props();

    const searchStore = getSearchStore();
    const todayIso = dateUtils.toISODate(dateUtils.getToday());

    let discover = $state<ExploreDiscoverState>({ ...DEFAULT_EXPLORE_STATE });
    let searchInput = $state("");
    let searchDebounce: ReturnType<typeof setTimeout> | null = null;
    let initializing = $state(true);
    let restoredFromSnapshot = false;
    let fallbackInitTimer: ReturnType<typeof setTimeout> | null = null;
    let lastRouteQuery = $state<string | null>(null);

    const showDiscoverControls = $derived(
        searchStore.mediaType === "both" ||
            searchStore.mediaType === "movie" ||
            searchStore.mediaType === "tv"
    );

    const showStudiosDirectory = $derived(
        searchStore.mediaType === "company" && !searchStore.rawSearchString
    );

    const genreOptions = $derived(getGenreOptions(searchStore.mediaType));
    const selectedGenreStrings = $derived(discover.genres.map(String));

    const activeChips = $derived(getActiveExploreChips(discover));

    const exploreHeading = $derived.by(() => {
        if (searchStore.rawSearchString) return "Search Results";
        switch (searchStore.mediaType) {
            case "movie":
                return "Explore Movies";
            case "tv":
                return "Explore TV Shows";
            case "person":
                return "Explore People";
            case "company":
                return "Explore Studios";
            default:
                return "Explore";
        }
    });

    function isItemInLibrary(item: TmdbListItem): boolean {
        if (item.mediaType !== "movie" && item.mediaType !== "tv") return false;
        const status = peekLibraryStatus("tmdb", String(item.id), item.mediaType);
        return status?.status === "found";
    }

    const visibleResults = $derived.by(() => {
        const raw = searchStore.results ?? [];
        if (!showDiscoverControls) {
            return raw;
        }
        return filterExploreItems(raw, discover, {
            enforceDiscoverFilters: !!searchStore.rawSearchString,
            todayIso,
            isInLibrary: isItemInLibrary
        });
    });

    const hasResults = $derived(visibleResults.length > 0);

    const backgroundImage = $derived(
        visibleResults[0]?.backdropPath ?? visibleResults[0]?.posterPath ?? null
    );

    const genreButtonLabel = $derived.by(() => {
        if (discover.genres.length === 0) return "Genre";
        if (discover.genres.length === 1) {
            return (
                genreOptions.find((g) => g.id === discover.genres[0])?.name ?? "Genre (1)"
            );
        }
        return `Genre (${discover.genres.length})`;
    });

    const yearButtonLabel = $derived(
        YEAR_WINDOW_OPTIONS.find((o) => o.value === discover.yearWindow)?.label ?? "Year"
    );

    const ratingButtonLabel = $derived(
        discover.ratingFloor === "0" ? "Min Rating" : `Rating ${discover.ratingFloor}+`
    );

    const languageButtonLabel = $derived(
        LANGUAGE_OPTIONS.find((l) => l.value === discover.language)?.label ?? "Language"
    );

    const sortButtonLabel = $derived(
        EXPLORE_SORT_OPTIONS.find((s) => s.value === discover.sortBy)?.label ??
            "Most Popular"
    );

    function syncDiscoverFilters() {
        searchStore.allowEmptySearch = true;
        const params = buildDiscoverFilterParams(discover, todayIso);
        searchStore.setFilters(params, true);
    }

    function applyTextSearch(raw: string) {
        const trimmed = raw.trim();
        if (!trimmed) {
            searchStore.rawSearchString = "";
            searchStore.searchQuery = "";
            searchStore.parsedSearch = null;
            searchStore.warnings = [];
            syncDiscoverFilters();
            return;
        }
        const parsed = parseSearchQuery(trimmed);
        searchStore.setSearch(trimmed, parsed);
        searchStore.search();
    }

    function handleSearchInput(e: Event) {
        const val = (e.currentTarget as HTMLInputElement).value;
        searchInput = val;
        if (searchDebounce) clearTimeout(searchDebounce);
        searchDebounce = setTimeout(() => applyTextSearch(val), 350);
    }

    function handleSearchSubmit(e: SubmitEvent) {
        e.preventDefault();
        if (searchDebounce) clearTimeout(searchDebounce);
        applyTextSearch(searchInput);
    }

    function selectPreset(presetId: ExplorePresetId) {
        discover = applyPresetToState(discover, presetId);
        syncDiscoverFilters();
    }

    function handleGenresChange(values: string[]) {
        discover = {
            ...discover,
            preset: "custom",
            genres: values.map(Number).filter(Number.isFinite)
        };
        syncDiscoverFilters();
    }

    function handleYearChange(value: string) {
        discover = {
            ...discover,
            preset: "custom",
            yearWindow: (value || "all") as ExploreYearWindow
        };
        syncDiscoverFilters();
    }

    function handleRatingChange(value: string) {
        discover = {
            ...discover,
            preset: "custom",
            ratingFloor: (value || "0") as ExploreRatingFloor
        };
        syncDiscoverFilters();
    }

    function handleLanguageChange(value: string) {
        discover = {
            ...discover,
            preset: "custom",
            language: value || ""
        };
        syncDiscoverFilters();
    }

    function handleSortChange(value: string) {
        discover = {
            ...discover,
            sortBy: value || "popularity.desc"
        };
        syncDiscoverFilters();
    }

    function toggleHideInLibrary() {
        discover = {
            ...discover,
            hideInLibrary: !discover.hideInLibrary
        };
    }

    function removeChip(chip: ExploreActiveChip) {
        if (chip.kind === "preset") {
            discover = applyPresetToState(discover, "custom");
        } else if (chip.kind === "genre") {
            const gid = Number(chip.value);
            discover = {
                ...discover,
                preset: "custom",
                genres: discover.genres.filter((g) => g !== gid)
            };
        } else if (chip.kind === "year") {
            discover = { ...discover, preset: "custom", yearWindow: "all" };
        } else if (chip.kind === "rating") {
            discover = { ...discover, preset: "custom", ratingFloor: "0" };
        } else if (chip.kind === "language") {
            discover = { ...discover, preset: "custom", language: "" };
        } else if (chip.kind === "studio") {
            discover = { ...discover, studioId: null };
        } else if (chip.kind === "hideInLibrary") {
            discover = { ...discover, hideInLibrary: false };
        }
        syncDiscoverFilters();
    }

    function clearAllFilters() {
        discover = { ...DEFAULT_EXPLORE_STATE };
        searchInput = "";
        searchStore.clear();
        searchStore.allowEmptySearch = true;
        if (searchStore.mediaType !== "company") {
            searchStore.search();
        }
    }

    function selectStudio(studio: ExploreStudioOption) {
        discover = {
            ...DEFAULT_EXPLORE_STATE,
            hideInLibrary: discover.hideInLibrary,
            studioId: studio.id
        };
        searchInput = "";
        searchStore.rawSearchString = "";
        searchStore.searchQuery = "";
        searchStore.parsedSearch = null;
        searchStore.mediaType = "both";
        syncDiscoverFilters();
    }

    async function handleMediaTypeChange(value: string) {
        const nextType = value as "both" | "movie" | "tv" | "person" | "company";
        searchStore.allowEmptySearch = nextType !== "company";
        await searchStore.setMediaType(nextType);
    }

    function handleFeelingLucky() {
        const pool =
            visibleResults.filter((i) => i.mediaType === "movie" || i.mediaType === "tv")
                .length > 0
                ? visibleResults.filter(
                      (i) => i.mediaType === "movie" || i.mediaType === "tv"
                  )
                : (data.fallbackLuckyPool ?? []);
        if (pool.length === 0) return;
        const pick = pool[Math.floor(Math.random() * pool.length)];
        const mediaType = pick.mediaType === "tv" ? "tv" : "movie";
        goto(
            resolve("/(protected)/details/media/[id]/[mediaType]", {
                id: String(pick.id),
                mediaType
            })
        );
    }

    function initializeFromRoute() {
        initializing = false;
        discover = { ...DEFAULT_EXPLORE_STATE, genres: [] };
        searchStore.clear();
        searchStore.mediaType = "both";
        lastRouteQuery = data.parsed?.query ?? "";
        if (data.parsed?.query) {
            searchInput = data.parsed.query;
            searchStore.syncQuery(data.parsed);
        } else {
            searchInput = "";
            searchStore.allowEmptySearch = true;
            syncDiscoverFilters();
        }
    }

    function captureExploreSnapshot(): ExploreHistorySnapshot {
        const cacheKey = exploreSnapshotCache.nextKey();
        exploreSnapshotCache.set(cacheKey, {
            discover,
            searchInput,
            mediaType: searchStore.mediaType as ExploreMediaType,
            rawSearchString: searchStore.rawSearchString,
            searchQuery: searchStore.searchQuery,
            parsedSearch: searchStore.parsedSearch,
            filterParams: searchStore.filterParams,
            warnings: searchStore.warnings,
            allowEmptySearch: searchStore.allowEmptySearch,
            scrollY: typeof window !== "undefined" ? window.scrollY : 0,
            kinds: searchStore.kinds
        });
        return {
            discover: { ...discover, genres: [...discover.genres] },
            searchInput,
            mediaType: searchStore.mediaType as ExploreMediaType,
            rawSearchString: searchStore.rawSearchString,
            searchQuery: searchStore.searchQuery,
            scrollY: typeof window !== "undefined" ? window.scrollY : 0,
            cacheKey
        };
    }

    async function restoreExploreSnapshot(saved: ExploreHistorySnapshot) {
        restoredFromSnapshot = true;
        initializing = false;
        if (fallbackInitTimer) {
            clearTimeout(fallbackInitTimer);
            fallbackInitTimer = null;
        }

        discover = {
            ...DEFAULT_EXPLORE_STATE,
            ...saved.discover,
            genres: [...(saved.discover?.genres ?? [])]
        };
        searchInput = saved.searchInput ?? "";
        lastRouteQuery = data.parsed?.query ?? "";

        const cached = saved.cacheKey ? exploreSnapshotCache.get(saved.cacheKey) : undefined;
        if (cached) {
            searchStore.cancelPendingRequests();
            searchStore.mediaType = cached.mediaType;
            searchStore.rawSearchString = cached.rawSearchString;
            searchStore.searchQuery = cached.searchQuery;
            searchStore.parsedSearch = cached.parsedSearch;
            searchStore.filterParams = { ...cached.filterParams };
            searchStore.warnings = [...cached.warnings];
            searchStore.allowEmptySearch = cached.allowEmptySearch;
            searchStore.kinds = cached.kinds;
            searchStore.error = null;
            searchStore.loading = false;

            if (typeof window !== "undefined" && cached.scrollY > 0) {
                await tick();
                window.scrollTo({ top: cached.scrollY, behavior: "instant" });
            }
            return;
        }

        // Fallback if JS memory cache was evicted (e.g., hard reload before pressing Back)
        searchStore.clear();
        searchStore.mediaType = saved.mediaType ?? "both";
        searchStore.allowEmptySearch = searchStore.mediaType !== "company";
        if (saved.rawSearchString?.trim()) {
            applyTextSearch(saved.rawSearchString);
        } else if (searchStore.mediaType !== "company") {
            syncDiscoverFilters();
        }
    }

    snapshot({
        id: "explore-discover-workbench",
        capture: captureExploreSnapshot,
        restore: restoreExploreSnapshot
    });

    afterNavigate((nav) => {
        if (fallbackInitTimer) {
            clearTimeout(fallbackInitTimer);
            fallbackInitTimer = null;
        }

        const routeQuery = data.parsed?.query ?? "";

        // Shallow URL update while already mounted on /explore (e.g., global header search)
        if (
            nav.type === "goto" &&
            nav.from?.url.pathname === nav.to?.url.pathname
        ) {
            initializing = false;
            if (routeQuery !== lastRouteQuery) {
                lastRouteQuery = routeQuery;
                if (routeQuery) {
                    searchInput = routeQuery;
                    searchStore.syncQuery(data.parsed);
                } else {
                    searchInput = "";
                    applyTextSearch("");
                }
            }
            return;
        }

        // Returning via browser Back/Forward: wait one tick so SvelteKit runs restoreExploreSnapshot()
        // before falling back to fresh init (and initial "enter" also restores sessionStorage snapshots).
        if (nav.type === "popstate" || nav.type === "enter") {
            restoredFromSnapshot = false;
            fallbackInitTimer = setTimeout(() => {
                fallbackInitTimer = null;
                if (!restoredFromSnapshot) {
                    initializeFromRoute();
                }
            }, 0);
            return;
        }

        initializeFromRoute();
    });

    // If `Hide In Library` removes most items on the current page, automatically
    // top up so the grid never looks sparsely empty when more pages exist.
    $effect(() => {
        if (
            discover.hideInLibrary &&
            showDiscoverControls &&
            !searchStore.loading &&
            searchStore.hasMore &&
            visibleResults.length < 18 &&
            (searchStore.results?.length ?? 0) < 120
        ) {
            void searchStore.loadMore();
        }
    });

    onDestroy(() => {
        if (searchDebounce) clearTimeout(searchDebounce);
        if (fallbackInitTimer) clearTimeout(fallbackInitTimer);
        searchStore.cancelPendingRequests();
    });

    const infiniteScroll: Attachment<HTMLDivElement> = (node) => {
        const observer = new IntersectionObserver(
            (entries) => {
                if (
                    entries[0].isIntersecting &&
                    !searchStore.loading &&
                    searchStore.hasMore &&
                    !showStudiosDirectory
                ) {
                    searchStore.loadMore();
                }
            },
            { threshold: 0.1 }
        );

        observer.observe(node);

        return () => {
            observer.disconnect();
            searchStore.cancelPendingRequests();
        };
    };
</script>

<svelte:head>
    <title>Explore - Riven</title>
</svelte:head>

<div class="relative min-h-screen w-full overflow-x-hidden">
    <!-- Immersive Subtle Backdrop -->
    {#if backgroundImage}
        <div class="fixed top-0 left-0 z-0 h-screen w-full transition-opacity duration-1000">
            {#key backgroundImage}
                <img
                    alt=""
                    class="absolute inset-0 h-full w-full object-cover opacity-20 blur-3xl"
                    src={backgroundImage}
                    loading="lazy"
                    transition:scale={{ duration: 1200, start: 1.08, opacity: 0 }} />
            {/key}
            <div class="bg-background/85 absolute inset-0 mix-blend-multiply"></div>
            <div
                class="from-background via-background/60 absolute inset-0 bg-linear-to-t to-transparent">
            </div>
        </div>
    {:else}
        <div class="pointer-events-none fixed inset-0 z-0">
            <div
                class="bg-primary/5 absolute top-[-20%] left-[-10%] h-150 w-150 rounded-full blur-[120px]">
            </div>
        </div>
    {/if}

    <PageShell width="wide" class="relative z-10 flex min-h-screen flex-col">
        <div class="flex flex-col gap-5">
            <!-- Header (Matching Library heading + Explore right toggle) -->
            <header class="flex flex-wrap items-end justify-between gap-4">
                <div class="space-y-2">
                    <h1
                        class="text-foreground text-3xl font-bold tracking-tight drop-shadow-md sm:text-4xl lg:text-5xl">
                        {exploreHeading}
                    </h1>
                    <div class="text-muted-foreground flex flex-wrap items-center gap-2">
                        <span class="font-mono text-xs tracking-widest uppercase">
                            {searchStore.rawSearchString ? "Search" : "Discover"}
                        </span>
                        <span class="bg-border h-px w-8"></span>
                        {#if searchStore.rawSearchString}
                            <span
                                class="bg-muted/50 border-border rounded-md border px-2 py-0.5 font-mono text-xs">
                                {searchStore.rawSearchString}
                            </span>
                        {/if}
                        {#if !showStudiosDirectory && !searchStore.loading}
                            <span class="text-primary font-mono text-sm tabular-nums">
                                {discover.hideInLibrary
                                    ? `${visibleResults.length.toLocaleString()} shown`
                                    : `${(searchStore.totalResults || visibleResults.length).toLocaleString()} titles`}
                            </span>
                        {/if}
                    </div>
                </div>

                <!-- Desktop type tabs -->
                <div class="hidden md:block">
                    <AnimatedToggle
                        options={[
                            { label: "All", value: "both" },
                            { label: "Movies", value: "movie" },
                            { label: "TV Shows", value: "tv" },
                            { label: "People", value: "person" },
                            { label: "Studios", value: "company" }
                        ]}
                        value={searchStore.mediaType}
                        onchange={handleMediaTypeChange} />
                </div>
            </header>

            <!-- Mobile type tabs -->
            <div class="overflow-x-auto md:hidden">
                <AnimatedToggle
                    options={[
                        { label: "All", value: "both" },
                        { label: "Movies", value: "movie" },
                        { label: "TV", value: "tv" },
                        { label: "People", value: "person" },
                        { label: "Studios", value: "company" }
                    ]}
                    value={searchStore.mediaType}
                    onchange={handleMediaTypeChange} />
            </div>

            <!-- Unified Library-Style Filter & Control Bar -->
            <form
                onsubmit={handleSearchSubmit}
                class="border-border bg-card/70 flex flex-wrap items-center gap-2 rounded-2xl border p-2 shadow-lg backdrop-blur-md md:gap-2.5">
                <!-- Search Input (left, matching Library) -->
                <div class="group relative w-full md:w-72 md:flex-initial">
                    <SearchIcon
                        class="text-muted-foreground group-focus-within:text-foreground pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 transition-colors" />
                    <Input
                        value={searchInput}
                        oninput={handleSearchInput}
                        aria-label="Search titles or shortcuts"
                        placeholder="Search titles, or genre:sci-fi..."
                        class="placeholder:text-muted-foreground hover:bg-muted/50 focus:bg-muted/80 h-10 rounded-xl border-transparent bg-transparent pr-8 pl-9 text-sm transition-all" />
                    {#if searchInput}
                        <button
                            type="button"
                            aria-label="Clear search"
                            onclick={() => {
                                searchInput = "";
                                applyTextSearch("");
                            }}
                            class="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2">
                            <X class="h-4 w-4" />
                        </button>
                    {/if}
                </div>

                {#if showDiscoverControls}
                    <div class="bg-border mx-0.5 hidden h-6 w-px md:block"></div>

                    <!-- Genre Multi-Select -->
                    <Select.Root
                        type="multiple"
                        value={selectedGenreStrings}
                        onValueChange={handleGenresChange}>
                        <Select.Trigger
                            aria-label="Genre"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 border-0 bg-transparent text-sm">
                            {genreButtonLabel}
                        </Select.Trigger>
                        <Select.Content class="max-h-72">
                            {#each genreOptions as opt (opt.id)}
                                <Select.Item value={String(opt.id)} label={opt.name} />
                            {/each}
                        </Select.Content>
                    </Select.Root>

                    <!-- Release Year / Window -->
                    <Select.Root
                        type="single"
                        value={discover.yearWindow}
                        onValueChange={handleYearChange}>
                        <Select.Trigger
                            aria-label="Release year"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 border-0 bg-transparent text-sm">
                            {yearButtonLabel}
                        </Select.Trigger>
                        <Select.Content>
                            {#each YEAR_WINDOW_OPTIONS as opt (opt.value)}
                                <Select.Item value={opt.value} label={opt.label} />
                            {/each}
                        </Select.Content>
                    </Select.Root>

                    <!-- Minimum Rating -->
                    <Select.Root
                        type="single"
                        value={discover.ratingFloor}
                        onValueChange={handleRatingChange}>
                        <Select.Trigger
                            aria-label="Minimum rating"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 border-0 bg-transparent text-sm">
                            {ratingButtonLabel}
                        </Select.Trigger>
                        <Select.Content>
                            {#each RATING_FLOOR_OPTIONS as opt (opt.value)}
                                <Select.Item value={opt.value} label={opt.label} />
                            {/each}
                        </Select.Content>
                    </Select.Root>

                    <!-- Original Language -->
                    <Select.Root
                        type="single"
                        value={discover.language}
                        onValueChange={handleLanguageChange}>
                        <Select.Trigger
                            aria-label="Language"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 border-0 bg-transparent text-sm">
                            {languageButtonLabel}
                        </Select.Trigger>
                        <Select.Content>
                            {#each LANGUAGE_OPTIONS as opt (opt.value)}
                                <Select.Item value={opt.value} label={opt.label} />
                            {/each}
                        </Select.Content>
                    </Select.Root>

                    <div class="bg-border mx-0.5 hidden h-6 w-px md:block"></div>

                    <!-- Sort -->
                    <Select.Root
                        type="single"
                        value={discover.sortBy}
                        onValueChange={handleSortChange}>
                        <Select.Trigger
                            aria-label="Sort by"
                            class="text-muted-foreground hover:bg-muted/50 data-value:text-foreground data-[state=open]:bg-muted h-9 gap-1.5 border-0 bg-transparent text-sm">
                            <ArrowUpDown class="size-3.5 shrink-0" />
                            <span>{sortButtonLabel}</span>
                        </Select.Trigger>
                        <Select.Content>
                            {#each EXPLORE_SORT_OPTIONS as opt (opt.value)}
                                <Select.Item value={opt.value} label={opt.label} />
                            {/each}
                        </Select.Content>
                    </Select.Root>

                    <div class="bg-border mx-0.5 hidden h-6 w-px xl:block"></div>

                    <!-- Hide In Library Toggle -->
                    <button
                        type="button"
                        aria-pressed={discover.hideInLibrary}
                        onclick={toggleHideInLibrary}
                        class={cn(
                            "inline-flex h-9 items-center gap-1.5 rounded-xl border px-3 text-sm font-medium transition-colors",
                            discover.hideInLibrary
                                ? "border-emerald-500/45 bg-emerald-500/15 text-emerald-200"
                                : "border-border/70 text-muted-foreground hover:bg-muted/50 hover:text-foreground bg-transparent"
                        )}>
                        <EyeOff class="h-3.5 w-3.5" />
                        <span>Hide In Library</span>
                    </button>
                {/if}

                <!-- Feeling Lucky (right side) -->
                <Button
                    type="button"
                    variant="outline"
                    onclick={handleFeelingLucky}
                    class="border-primary/40 text-primary hover:bg-primary/10 hover:text-primary ml-auto h-9 gap-1.5 rounded-xl bg-transparent px-3.5 text-sm font-semibold">
                    <Sparkles class="h-4 w-4" />
                    <span>Feeling Lucky</span>
                </Button>
            </form>

            <!-- Targeted Presets & Active Filter Chips -->
            {#if showDiscoverControls}
                <div class="flex flex-col gap-2">
                    <div
                        class="flex flex-nowrap items-center gap-2 overflow-x-auto pb-1 md:flex-wrap md:overflow-visible md:pb-0">
                        {#each EXPLORE_PRESETS as preset (preset.id)}
                            {@const active = discover.preset === preset.id}
                            <button
                                type="button"
                                onclick={() => selectPreset(preset.id)}
                                class={cn(
                                    "shrink-0 rounded-full border px-3.5 py-1.5 text-sm font-medium transition-colors",
                                    active
                                        ? "border-primary bg-primary text-primary-foreground font-semibold"
                                        : "border-border/70 bg-card/50 text-muted-foreground hover:text-foreground hover:bg-accent/50"
                                )}>
                                {preset.label}
                            </button>
                        {/each}
                    </div>

                    {#if activeChips.length > 0 || searchStore.rawSearchString}
                        <div class="flex flex-wrap items-center gap-2">
                            {#each activeChips as chip (`${chip.kind}-${chip.value}`)}
                                <button
                                    type="button"
                                    onclick={() => removeChip(chip)}
                                    class="border-border bg-card/80 text-foreground hover:border-primary/50 inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium transition-colors">
                                    <span>{chip.label}</span>
                                    <X class="text-muted-foreground h-3 w-3" />
                                </button>
                            {/each}
                            <button
                                type="button"
                                onclick={clearAllFilters}
                                class="text-muted-foreground hover:text-foreground px-1 text-xs font-semibold">
                                Clear filters
                            </button>
                        </div>
                    {/if}
                </div>
            {/if}

            <!-- Warnings -->
            {#if searchStore.warnings?.length > 0}
                <div
                    class="rounded-lg border border-yellow-500 bg-yellow-500/10 p-4 text-yellow-600 dark:text-yellow-500">
                    <p class="font-semibold">Warnings</p>
                    <ul class="mt-1 list-disc pl-5 text-sm">
                        {#each searchStore.warnings as warning (warning)}
                            <li>{warning}</li>
                        {/each}
                    </ul>
                </div>
            {/if}

            <!-- Error -->
            {#if searchStore.error}
                <div class="rounded-lg border border-red-500 bg-red-500/10 p-4 text-red-500">
                    <p class="font-semibold">Error</p>
                    <p class="text-sm">{searchStore.error}</p>
                </div>
            {/if}

            <!-- Content Area -->
            {#if showStudiosDirectory}
                <div class="flex flex-col gap-4 py-2">
                    <p class="text-muted-foreground text-sm">
                        Pick a studio to filter Explore directly by its catalog, or open its full
                        studio page.
                    </p>
                    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                        {#each POPULAR_EXPLORE_STUDIOS as studio (studio.id)}
                            <div
                                class="border-border/70 bg-card/65 hover:border-primary/45 flex items-center justify-between gap-3 rounded-xl border p-4 backdrop-blur-sm transition-colors">
                                <button
                                    type="button"
                                    onclick={() => selectStudio(studio)}
                                    class="flex min-w-0 flex-1 items-center gap-3 text-left">
                                    <div
                                        class="bg-primary/12 text-primary flex size-10 shrink-0 items-center justify-center rounded-lg">
                                        <Building2 class="size-5" />
                                    </div>
                                    <div class="min-w-0 flex-1">
                                        <p class="text-foreground truncate text-base font-semibold">
                                            {studio.name}
                                        </p>
                                        <p class="text-muted-foreground truncate text-xs">
                                            {studio.tagline}
                                        </p>
                                    </div>
                                </button>
                                <a
                                    href={resolve("/(protected)/details/entity/[id]/[type]", {
                                        id: String(studio.id),
                                        type: "company"
                                    })}
                                    title={`Open ${studio.name} catalog page`}
                                    class="text-muted-foreground hover:text-primary shrink-0 rounded-md p-1.5 transition-colors">
                                    <ExternalLink class="size-4" />
                                </a>
                            </div>
                        {/each}
                    </div>
                </div>
            {:else if hasResults}
                <div
                    class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-7 2xl:grid-cols-9">
                    {#each visibleResults as item (`${item.indexer}-${item.mediaType}-${item.id}`)}
                        <ListItem data={item} indexer={item.indexer} type={item.mediaType} />
                    {/each}
                    {#if searchStore.loading}
                        {#each Array.from({ length: 7 }, (_, i) => i) as i (i)}
                            <div class="aspect-2/3 w-full">
                                <PortraitCardSkeleton />
                            </div>
                        {/each}
                    {/if}
                </div>
            {:else if searchStore.loading || initializing}
                <div
                    class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-7 2xl:grid-cols-9">
                    {#each Array.from({ length: 14 }, (_, i) => i) as i (i)}
                        <div class="aspect-2/3 w-full">
                            <PortraitCardSkeleton />
                        </div>
                    {/each}
                </div>
            {:else}
                <div class="flex flex-col items-center justify-center gap-2 py-16 text-center">
                    <p class="text-muted-foreground text-lg">No matching titles found</p>
                    <p class="text-muted-foreground text-sm">
                        {discover.hideInLibrary
                            ? "Try adjusting filters or turning off Hide In Library."
                            : "Try adjusting your search or filter criteria."}
                    </p>
                    <Button
                        variant="outline"
                        size="sm"
                        onclick={clearAllFilters}
                        class="text-muted-foreground hover:text-foreground border-border/60 mt-2 bg-transparent text-sm">
                        Reset Discover Filters
                    </Button>
                </div>
            {/if}

            <div {@attach infiniteScroll}></div>
        </div>
    </PageShell>
</div>
