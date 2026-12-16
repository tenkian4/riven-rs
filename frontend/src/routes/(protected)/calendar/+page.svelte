<script lang="ts">
    import { resolve } from "$app/paths";
    import { page } from "$app/state";
    import { can } from "#lib/permissions.js";
    import PageShell from "#lib/components/page-shell.svelte";
    import Diagnosis from "#lib/components/media/riven/diagnosis.svelte";
    import ItemTimeline from "#lib/components/media/riven/item-timeline.svelte";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import * as dateUtils from "#lib/utils/date.js";
    import {
        buildCalendarIcs,
        buildMonthGridCells,
        buildWeekGridCells,
        filterCalendarEvents,
        formatLocalAirTime,
        normalizeCalendarEvents,
        summarizeMonthEvents,
        type CalendarDisplayEvent,
        type CalendarGridCell,
        type CalendarReleaseKind,
        type CalendarStatusFilter,
        type CalendarViewMode
    } from "#lib/utils/calendar-view.js";
    import { cn } from "#lib/utils.js";
    import {
        type CalendarDate,
        getLocalTimeZone,
        parseDate,
        startOfMonth
    } from "@internationalized/date";
    import CalendarDays from "@lucide/svelte/icons/calendar-days";
    import ChevronLeft from "@lucide/svelte/icons/chevron-left";
    import ChevronRight from "@lucide/svelte/icons/chevron-right";
    import Download from "@lucide/svelte/icons/download";
    import Film from "@lucide/svelte/icons/film";
    import Search from "@lucide/svelte/icons/search";
    import Sparkles from "@lucide/svelte/icons/sparkles";
    import Stethoscope from "@lucide/svelte/icons/stethoscope";
    import Clock from "@lucide/svelte/icons/clock";
    import Tv from "@lucide/svelte/icons/tv";
    import X from "@lucide/svelte/icons/x";
    import { MediaQuery } from "svelte/reactivity";
    import type { PageData } from "./$types";

    let { data }: { data: PageData } = $props();

    const isNarrow = new MediaQuery("max-width: 1023px");
    const today = dateUtils.getToday();
    const todayKey = dateUtils.toISODate(today);

    const monthFormat = new Intl.DateTimeFormat("en-US", { month: "long" });
    const fullDayFormat = new Intl.DateTimeFormat("en-US", {
        weekday: "long",
        month: "short",
        day: "numeric"
    });
    const shortDayFormat = new Intl.DateTimeFormat("en-US", {
        weekday: "short",
        month: "short",
        day: "numeric"
    });
    const dayNames = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];

    let anchorDate = $state<CalendarDate>(today);
    let selectedDateKey = $state<string>(todayKey);
    let chosenView = $state<CalendarViewMode | null>(null);
    let statusFilter = $state<CalendarStatusFilter>("all");
    let searchQuery = $state("");
    let enabledKinds = $state<Record<CalendarReleaseKind, boolean>>({
        movie: true,
        streaming: true,
        episode: true,
        show: true,
        season: true
    });

    const viewModes: CalendarViewMode[] = ["month", "week", "agenda"];
    const viewMode = $derived<CalendarViewMode>(
        chosenView ?? (isNarrow.current ? "agenda" : "month")
    );

    const typeFilterOptions: Array<{
        kind: CalendarReleaseKind;
        label: string;
        dotClass: string;
        activeClass: string;
    }> = [
        {
            kind: "movie",
            label: "Movies",
            dotClass: "bg-orange-400",
            activeClass: "border-orange-500/45 bg-orange-500/15 text-orange-200"
        },
        {
            kind: "streaming",
            label: "Streaming",
            dotClass: "bg-purple-400",
            activeClass: "border-purple-500/45 bg-purple-500/15 text-purple-200"
        },
        {
            kind: "episode",
            label: "Episodes",
            dotClass: "bg-sky-400",
            activeClass: "border-sky-500/45 bg-sky-500/15 text-sky-200"
        },
        {
            kind: "show",
            label: "Shows",
            dotClass: "bg-indigo-400",
            activeClass: "border-indigo-500/45 bg-indigo-500/15 text-indigo-200"
        },
        {
            kind: "season",
            label: "Seasons",
            dotClass: "bg-teal-400",
            activeClass: "border-teal-500/45 bg-teal-500/15 text-teal-200"
        }
    ];

    const canDiagnose = $derived(can(page.data.permissions, "RETRY_ITEMS"));

    let diagnosisOpen = $state(false);
    let timelineOpen = $state(false);
    let inspectTarget = $state<{
        itemId: number;
        title: string;
        lastState: string;
        indexer: "tmdb" | "tvdb" | null;
        externalId: string | null;
    } | null>(null);

    const allEvents = $derived(normalizeCalendarEvents(data.items ?? [], todayKey));

    const monthFilteredByType = $derived(
        filterCalendarEvents(allEvents, {
            enabledKinds,
            status: "all",
            query: searchQuery
        })
    );

    const monthSummary = $derived(
        summarizeMonthEvents(monthFilteredByType, anchorDate.year, anchorDate.month)
    );

    const visibleEvents = $derived(
        filterCalendarEvents(allEvents, {
            enabledKinds,
            status: statusFilter,
            query: searchQuery
        })
    );

    const eventsByDate = $derived.by(() => {
        const grouped: Record<string, CalendarDisplayEvent[]> = {};
        for (const ev of visibleEvents) {
            const list = grouped[ev.dateKey] ?? [];
            list.push(ev);
            grouped[ev.dateKey] = list;
        }
        return grouped;
    });

    const monthCells = $derived(
        buildMonthGridCells(anchorDate.year, anchorDate.month, todayKey)
    );

    const weekCells = $derived(
        buildWeekGridCells(anchorDate.year, anchorDate.month, anchorDate.day, todayKey)
    );

    const monthPrefix = $derived(
        `${String(anchorDate.year).padStart(4, "0")}-${String(anchorDate.month).padStart(2, "0")}-`
    );

    const agendaDateKeys = $derived.by(() => {
        const keys = Object.keys(eventsByDate).sort();
        if (searchQuery.trim() || statusFilter === "missed") {
            return keys;
        }
        return keys.filter((k) => k.startsWith(monthPrefix));
    });

    const selectedDayEvents = $derived(eventsByDate[selectedDateKey] ?? []);

    const selectedDayLabel = $derived.by(() => {
        try {
            return fullDayFormat.format(
                parseDate(selectedDateKey).toDate(getLocalTimeZone())
            );
        } catch {
            return selectedDateKey;
        }
    });

    const selectedDaySummary = $derived.by(() => {
        let ready = 0;
        let missed = 0;
        let streaming = 0;
        let upcoming = 0;
        for (const ev of selectedDayEvents) {
            if (ev.status === "ready") ready += 1;
            else if (ev.status === "missed") missed += 1;
            else if (ev.releaseKind === "streaming") streaming += 1;
            else upcoming += 1;
        }
        const parts: string[] = [
            `${selectedDayEvents.length} ${selectedDayEvents.length === 1 ? "release" : "releases"}`
        ];
        if (ready > 0) parts.push(`${ready} ready`);
        if (upcoming > 0) parts.push(`${upcoming} airing`);
        if (streaming > 0) parts.push(`${streaming} streaming`);
        if (missed > 0) parts.push(`${missed} missed`);
        return parts.join(" · ");
    });

    const nextVisibleReleaseKey = $derived.by(() => {
        const keys = Object.keys(eventsByDate).sort();
        return keys.find((k) => k >= selectedDateKey) ?? keys[0] ?? null;
    });

    function navigate(direction: "prev" | "next") {
        const delta = direction === "prev" ? -1 : 1;
        if (viewMode === "week") {
            anchorDate = anchorDate.add({ weeks: delta });
            selectedDateKey = dateUtils.toISODate(anchorDate);
        } else {
            anchorDate = startOfMonth(anchorDate).add({ months: delta });
            selectedDateKey =
                anchorDate.year === today.year && anchorDate.month === today.month
                    ? todayKey
                    : dateUtils.toISODate(anchorDate);
        }
    }

    function jumpToToday() {
        anchorDate = today;
        selectedDateKey = todayKey;
    }

    function selectDay(cell: CalendarGridCell) {
        selectedDateKey = cell.dateKey;
        if (!cell.isCurrentMonth && viewMode === "month") {
            anchorDate = parseDate(cell.dateKey);
        }
    }

    function jumpToDate(dateKey: string) {
        selectedDateKey = dateKey;
        anchorDate = parseDate(dateKey);
    }

    function toggleStatus(target: CalendarStatusFilter) {
        statusFilter = statusFilter === target ? "all" : target;
    }

    function itemHref(ev: CalendarDisplayEvent): string | null {
        const mediaType = ev.itemType === "movie" ? "movie" : "tv";
        if (mediaType === "tv") {
            if (ev.tvdbId) {
                return `${resolve("/(protected)/details/media/[id]/[mediaType]", { id: ev.tvdbId, mediaType })}?indexer=tvdb`;
            }
            if (ev.tmdbId) {
                return resolve("/(protected)/details/media/[id]/[mediaType]", {
                    id: ev.tmdbId,
                    mediaType
                });
            }
        } else {
            if (ev.tmdbId) {
                return resolve("/(protected)/details/media/[id]/[mediaType]", {
                    id: ev.tmdbId,
                    mediaType
                });
            }
            if (ev.tvdbId) {
                return `${resolve("/(protected)/details/media/[id]/[mediaType]", { id: ev.tvdbId, mediaType })}?indexer=tvdb`;
            }
        }
        return null;
    }

    function pillStyle(ev: CalendarDisplayEvent): {
        box: string;
        bar: string;
        badge: string;
        badgeText: string;
    } {
        if (ev.status === "ready") {
            return {
                box: "border-emerald-500/35 bg-emerald-500/12 text-emerald-100 hover:bg-emerald-500/20",
                bar: "bg-emerald-400",
                badge: "border-emerald-500/45 bg-emerald-500/20 text-emerald-200",
                badgeText: "Ready"
            };
        }
        if (ev.status === "missed") {
            return {
                box: "border-amber-500/50 bg-amber-500/15 text-amber-100 hover:bg-amber-500/25",
                bar: "bg-amber-400",
                badge: "border-amber-500/50 bg-amber-500/20 text-amber-200",
                badgeText: "Missed"
            };
        }
        if (ev.releaseKind === "streaming") {
            return {
                box: "border-purple-500/45 bg-purple-500/15 text-purple-100 hover:bg-purple-500/25",
                bar: "bg-purple-400",
                badge: "border-purple-500/50 bg-purple-500/20 text-purple-200",
                badgeText: "Streaming"
            };
        }
        if (ev.releaseKind === "movie") {
            return {
                box: "border-orange-500/40 bg-orange-500/15 text-orange-100 hover:bg-orange-500/25",
                bar: "bg-orange-400",
                badge: "border-orange-500/45 bg-orange-500/20 text-orange-200",
                badgeText: "Theatrical"
            };
        }
        if (ev.releaseKind === "show") {
            return {
                box: "border-indigo-500/40 bg-indigo-500/15 text-indigo-100 hover:bg-indigo-500/25",
                bar: "bg-indigo-400",
                badge: "border-indigo-500/45 bg-indigo-500/20 text-indigo-200",
                badgeText: "Premiere"
            };
        }
        return {
            box: "border-sky-500/40 bg-sky-500/14 text-sky-100 hover:bg-sky-500/22",
            bar: "bg-sky-400",
            badge: "border-sky-500/45 bg-sky-500/20 text-sky-200",
            badgeText: ev.dateKey === todayKey ? "Today" : "Upcoming"
        };
    }

    function openModal(ev: CalendarDisplayEvent, mode: "diagnosis" | "timeline") {
        const isMovie = ev.itemType === "movie";
        const indexer = isMovie
            ? ev.tmdbId
                ? "tmdb"
                : ev.tvdbId
                  ? "tvdb"
                  : null
            : ev.tvdbId
              ? "tvdb"
              : ev.tmdbId
                ? "tmdb"
                : null;
        const externalId = indexer === "tmdb" ? ev.tmdbId : ev.tvdbId;
        inspectTarget = {
            itemId: ev.itemId,
            title: ev.showTitle,
            lastState: ev.lastState,
            indexer,
            externalId
        };
        if (mode === "diagnosis") {
            diagnosisOpen = true;
        } else {
            timelineOpen = true;
        }
    }

    function exportIcs() {
        const content = buildCalendarIcs(visibleEvents);
        const blob = new Blob([content], { type: "text/calendar;charset=utf-8" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = `riven-calendar-${anchorDate.year}-${String(anchorDate.month).padStart(2, "0")}.ics`;
        a.click();
        URL.revokeObjectURL(url);
    }

    function formatAgendaDayHeading(dateKey: string): string {
        try {
            const formatted = shortDayFormat.format(
                parseDate(dateKey).toDate(getLocalTimeZone())
            );
            if (dateKey === todayKey) return `Today · ${formatted}`;
            return formatted;
        } catch {
            return dateKey;
        }
    }
</script>

<svelte:head>
    <title>Calendar - Riven</title>
</svelte:head>

{#snippet releaseCard(ev: CalendarDisplayEvent, compactPanel = true)}
    {@const style = pillStyle(ev)}
    {@const href = itemHref(ev)}
    {@const airTime = formatLocalAirTime(ev.airedAtUtc)}
    <div
        class={cn(
            "bg-card/85 rounded-lg border p-2.5 transition-colors",
            ev.status === "ready"
                ? "border-emerald-500/35"
                : ev.status === "missed"
                  ? "border-amber-500/45"
                  : ev.releaseKind === "streaming"
                    ? "border-purple-500/40"
                    : "border-border/80"
        )}>
        <div class="flex gap-3">
            {#if ev.posterPath}
                <img
                    src={ev.posterPath}
                    alt={ev.showTitle}
                    loading="lazy"
                    class={cn(
                        "border-border/70 shrink-0 rounded-md border object-cover",
                        compactPanel ? "h-[76px] w-[52px]" : "h-[68px] w-[46px]"
                    )} />
            {:else}
                <div
                    class={cn(
                        "border-border/70 bg-muted/40 text-muted-foreground flex shrink-0 items-center justify-center rounded-md border",
                        compactPanel ? "h-[76px] w-[52px]" : "h-[68px] w-[46px]"
                    )}>
                    {#if ev.itemType === "movie"}
                        <Film class="h-4 w-4" />
                    {:else}
                        <Tv class="h-4 w-4" />
                    {/if}
                </div>
            {/if}

            <div class="min-w-0 flex-1">
                    <div class="flex items-start justify-between gap-2">
                        {#if href}
                            <a
                                {href}
                                class="text-foreground hover:text-primary truncate text-base font-semibold no-underline">
                                {ev.showTitle}
                            </a>
                        {:else}
                            <span class="text-foreground truncate text-base font-semibold">
                                {ev.showTitle}
                            </span>
                        {/if}
                        <span
                            class={cn(
                                "shrink-0 rounded-full border px-2.5 py-0.5 text-xs font-semibold",
                                style.badge
                            )}>
                            {style.badgeText}
                        </span>
                    </div>

                    <p class="text-muted-foreground mt-0.5 truncate text-sm">{ev.subtitle}</p>

                    <p class="text-muted-foreground/85 mt-1 truncate text-xs">
                        {#if ev.network}{ev.network}{/if}
                        {#if ev.network && airTime} · {/if}
                        {#if airTime}{airTime}{/if}
                        {#if !ev.network && !airTime}State: {ev.lastState}{/if}
                    </p>

                    <div class="mt-2.5 flex flex-wrap items-center gap-3.5 text-xs">
                        {#if href}
                            <a
                                {href}
                                class="text-primary font-semibold no-underline hover:underline">
                                View Details →
                            </a>
                        {/if}
                        {#if ev.tmdbId || ev.tvdbId}
                            <button
                                type="button"
                                onclick={() => openModal(ev, "timeline")}
                                class="text-muted-foreground hover:text-foreground inline-flex items-center gap-1 transition-colors">
                                <Clock class="h-3.5 w-3.5" />
                                Timeline
                            </button>
                        {/if}
                        {#if canDiagnose && ev.status !== "ready"}
                            <button
                                type="button"
                                onclick={() => openModal(ev, "diagnosis")}
                                class={cn(
                                    "inline-flex items-center gap-1 transition-colors",
                                    ev.status === "missed"
                                        ? "font-medium text-amber-300 hover:text-amber-200"
                                        : "text-muted-foreground hover:text-foreground"
                                )}>
                                <Stethoscope class="h-3.5 w-3.5" />
                                Diagnose
                            </button>
                        {/if}
                    </div>
            </div>
        </div>
    </div>
{/snippet}

<PageShell width="wide" class="mt-0 gap-5 pt-6 md:mt-0 md:px-8 md:pt-20 xl:px-10">
    <!-- Top Header & Monthly Summary -->
    <header class="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
        <div class="space-y-1.5">
            <h1 class="text-foreground text-3xl font-bold tracking-tight sm:text-4xl lg:text-5xl">
                {monthFormat.format(anchorDate.toDate(getLocalTimeZone()))}
                {anchorDate.year}
            </h1>
            <p class="text-muted-foreground text-sm">
                Release schedule across movies, shows, and streaming dates
            </p>
        </div>

        <div class="flex flex-wrap items-center gap-2.5">
            <!-- Monthly KPI Summary Pills -->
            <button
                type="button"
                onclick={() => toggleStatus("upcoming")}
                class={cn(
                    "bg-card/80 border-border hover:border-sky-500/45 flex flex-col rounded-lg border px-3.5 py-2 text-left transition-colors",
                    statusFilter === "upcoming" && "border-sky-400/70 bg-sky-500/10"
                )}>
                <span class="text-muted-foreground text-xs font-semibold uppercase tracking-wider">
                    Upcoming
                </span>
                <span class="text-base font-bold text-sky-400 tabular-nums">
                    {monthSummary.upcoming} {monthSummary.upcoming === 1 ? "release" : "releases"}
                </span>
            </button>

            <button
                type="button"
                onclick={() => toggleStatus("ready")}
                class={cn(
                    "bg-card/80 border-border hover:border-emerald-500/45 flex flex-col rounded-lg border px-3.5 py-2 text-left transition-colors",
                    statusFilter === "ready" && "border-emerald-400/70 bg-emerald-500/10"
                )}>
                <span class="text-muted-foreground text-xs font-semibold uppercase tracking-wider">
                    Downloaded
                </span>
                <span class="text-base font-bold text-emerald-400 tabular-nums">
                    {monthSummary.ready} ready
                </span>
            </button>

            <button
                type="button"
                onclick={() => toggleStatus("missed")}
                class={cn(
                    "bg-card/80 flex flex-col rounded-lg border px-3.5 py-2 text-left transition-colors",
                    monthSummary.missed > 0
                        ? "border-amber-500/45 hover:border-amber-400"
                        : "border-border hover:border-amber-500/40",
                    statusFilter === "missed" && "border-amber-400 bg-amber-500/15"
                )}>
                <span class="text-xs font-semibold uppercase tracking-wider text-amber-400">
                    Missed
                </span>
                <span class="text-base font-bold text-amber-300 tabular-nums">
                    {monthSummary.missed} pending
                </span>
            </button>

            <!-- Navigation & .ics Export -->
            <div class="flex items-center gap-1.5">
                <Button
                    variant="outline"
                    size="icon"
                    aria-label="Previous"
                    class="h-9 w-9"
                    onclick={() => navigate("prev")}>
                    <ChevronLeft class="h-4 w-4" />
                </Button>
                <Button variant="outline" onclick={jumpToToday} class="h-9 px-3.5 text-sm font-semibold">
                    Today
                </Button>
                <Button
                    variant="outline"
                    size="icon"
                    aria-label="Next"
                    class="h-9 w-9"
                    onclick={() => navigate("next")}>
                    <ChevronRight class="h-4 w-4" />
                </Button>
                <Button
                    variant="outline"
                    onclick={exportIcs}
                    title="Export currently filtered calendar items as an .ics file"
                    class="h-9 gap-1.5 px-3 text-sm">
                    <Download class="h-4 w-4" />
                    <span class="hidden sm:inline">Export .ics</span>
                </Button>
            </div>
        </div>
    </header>

    <!-- Unified Control Bar (Search left -> Filters middle -> View mode right, matching Library) -->
    <section
        class="border-border bg-card/70 flex flex-wrap items-center gap-2.5 rounded-2xl border p-2.5 shadow-lg backdrop-blur-md">
        <!-- Search Input (left, matching Library) -->
        <div class="group relative min-w-[200px] flex-1 md:w-64 md:flex-initial">
            <Search
                class="text-muted-foreground group-focus-within:text-foreground pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 transition-colors" />
            <Input
                bind:value={searchQuery}
                aria-label="Filter calendar titles"
                placeholder="Search titles..."
                class="placeholder:text-muted-foreground hover:bg-muted/50 focus:bg-muted/80 h-10 rounded-xl border-transparent bg-transparent pr-8 pl-9 text-sm transition-all" />
            {#if searchQuery}
                <button
                    type="button"
                    aria-label="Clear filter"
                    onclick={() => (searchQuery = "")}
                    class="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2">
                    <X class="h-4 w-4" />
                </button>
            {/if}
        </div>

        <div aria-hidden="true" class="bg-border mx-0.5 hidden h-6 w-px md:block"></div>

        <!-- Type Filter Pills -->
        <div class="flex flex-wrap items-center gap-1.5">
            {#each typeFilterOptions as opt (opt.kind)}
                {@const active = enabledKinds[opt.kind]}
                <button
                    type="button"
                    aria-pressed={active}
                    onclick={() => (enabledKinds[opt.kind] = !enabledKinds[opt.kind])}
                    class={cn(
                        "inline-flex items-center gap-2 rounded-full border px-3 py-1.5 text-sm font-medium transition-colors",
                        active
                            ? opt.activeClass
                            : "border-border/70 bg-background/40 text-muted-foreground hover:text-foreground"
                    )}>
                    <span
                        class={cn(
                            "h-2 w-2 rounded-full",
                            active ? opt.dotClass : "bg-muted-foreground/50"
                        )}></span>
                    {opt.label}
                </button>
            {/each}
        </div>

        <div aria-hidden="true" class="bg-border mx-0.5 hidden h-6 w-px xl:block"></div>

        <!-- Status Filter Segmented Switch -->
        <div class="border-border bg-background/80 inline-flex rounded-lg border p-0.5">
            {#each [
                { key: "all", label: "All" },
                { key: "ready", label: "Ready" },
                { key: "upcoming", label: "Upcoming" },
                { key: "missed", label: "Missed" }
            ] as const as item (item.key)}
                <button
                    type="button"
                    onclick={() => (statusFilter = item.key)}
                    class={cn(
                        "rounded-md px-3 py-1 text-sm font-medium transition-colors",
                        statusFilter === item.key
                            ? "bg-muted text-foreground font-semibold"
                            : item.key === "missed"
                              ? "text-amber-300/85 hover:text-amber-200"
                              : "text-muted-foreground hover:text-foreground"
                    )}>
                    {item.label}
                </button>
            {/each}
        </div>

        <!-- View Mode Segmented Switch (right-aligned, matching Library's Grid/List toggle) -->
        <div class="border-border bg-background/80 ml-auto inline-flex rounded-lg border p-0.5">
            {#each viewModes as mode (mode)}
                <button
                    type="button"
                    onclick={() => (chosenView = mode)}
                    class={cn(
                        "rounded-md px-3.5 py-1 text-sm font-semibold capitalize transition-colors",
                        viewMode === mode
                            ? "bg-primary text-primary-foreground shadow-xs"
                            : "text-muted-foreground hover:text-foreground"
                    )}>
                    {mode}
                </button>
            {/each}
        </div>
    </section>

    <!-- Main Calendar Workspace: Left Calendar View + Right Selected Day Panel -->
    <div class="grid grid-cols-1 items-start gap-4 lg:grid-cols-[minmax(0,1fr)_360px] xl:grid-cols-[minmax(0,1fr)_384px] 2xl:grid-cols-[minmax(0,1fr)_420px]">
        <!-- LEFT: Month / Week / Agenda -->
        <section class="border-border/70 bg-card/45 min-w-0 overflow-hidden rounded-xl border">
            {#if viewMode === "month"}
                <div class="overflow-x-auto">
                    <div class="min-w-[680px]">
                        <div class="border-border/70 bg-muted/40 grid grid-cols-7 border-b">
                            {#each dayNames as dayName (dayName)}
                                <div
                                    class="text-muted-foreground px-2 py-2.5 text-center text-xs font-bold tracking-wider">
                                    {dayName}
                                </div>
                            {/each}
                        </div>

                        <div class="bg-border/50 grid grid-cols-7 gap-px">
                            {#each monthCells as cell (cell.dateKey)}
                                {@const dayEvents = eventsByDate[cell.dateKey] ?? []}
                                {@const isSelected = cell.dateKey === selectedDateKey}
                                <div
                                    class={cn(
                                        "relative min-h-[136px] p-2 transition-colors xl:min-h-[158px] xl:p-2.5 2xl:min-h-[176px]",
                                        cell.isCurrentMonth
                                            ? "bg-background/80 hover:bg-accent/25"
                                            : "bg-muted/20 text-muted-foreground/60 hover:bg-muted/30",
                                        cell.isToday && "bg-primary/5",
                                        isSelected && "ring-primary/80 bg-primary/8 ring-1 ring-inset"
                                    )}>
                                    <button
                                        type="button"
                                        aria-label={`Select ${cell.dateKey}`}
                                        onclick={() => selectDay(cell)}
                                        class="focus-visible:ring-primary/70 absolute inset-0 z-0 cursor-pointer focus-visible:ring-2 focus-visible:outline-none">
                                    </button>
                                    <div class="pointer-events-none relative z-10 mb-2 flex items-center justify-between gap-1">
                                        <div class="flex items-center gap-1.5">
                                            <span
                                                class={cn(
                                                    "inline-flex size-7 items-center justify-center rounded-md text-sm font-bold tabular-nums",
                                                    cell.isToday
                                                        ? "bg-primary text-primary-foreground"
                                                        : cell.isCurrentMonth
                                                          ? "text-foreground"
                                                          : "text-muted-foreground/60"
                                                )}>
                                                {cell.day}
                                            </span>
                                            {#if cell.isToday}
                                                <span class="text-primary text-[11px] font-bold tracking-wide">
                                                    TODAY
                                                </span>
                                            {/if}
                                        </div>
                                        {#if dayEvents.length > 0}
                                            <span
                                                class={cn(
                                                    "rounded-full px-2 py-0.5 text-xs font-semibold tabular-nums",
                                                    cell.isToday
                                                        ? "bg-primary/20 text-primary"
                                                        : "bg-muted text-muted-foreground"
                                                )}>
                                                {dayEvents.length}
                                            </span>
                                        {/if}
                                    </div>

                                    <div class="relative z-10 space-y-1.5">
                                        {#each dayEvents.slice(0, 4) as ev (ev.id)}
                                            {@const style = pillStyle(ev)}
                                            {@const href = itemHref(ev)}
                                            {#if href}
                                                <a
                                                    {href}
                                                    title={`${ev.showTitle} · ${ev.subtitle} (${ev.lastState})`}
                                                    class={cn(
                                                        "relative flex items-center overflow-hidden rounded border py-1.5 pr-2 pl-2.5 text-xs font-medium no-underline transition-colors",
                                                        style.box
                                                    )}>
                                                    <span
                                                        class={cn(
                                                            "absolute inset-y-0 left-0 w-[3px]",
                                                            style.bar
                                                        )}></span>
                                                    <span class="truncate">{ev.compactLabel}</span>
                                                </a>
                                            {:else}
                                                <div
                                                    class={cn(
                                                        "relative flex items-center overflow-hidden rounded border py-1.5 pr-2 pl-2.5 text-xs font-medium",
                                                        style.box
                                                    )}>
                                                    <span
                                                        class={cn(
                                                            "absolute inset-y-0 left-0 w-[3px]",
                                                            style.bar
                                                        )}></span>
                                                    <span class="truncate">{ev.compactLabel}</span>
                                                </div>
                                            {/if}
                                        {/each}

                                        {#if dayEvents.length > 4}
                                            <button
                                                type="button"
                                                onclick={() => selectDay(cell)}
                                                class="text-primary hover:underline w-full px-1 text-left text-xs font-semibold">
                                                +{dayEvents.length - 4} more in panel →
                                            </button>
                                        {/if}
                                    </div>
                                </div>
                            {/each}
                        </div>
                    </div>
                </div>
            {:else if viewMode === "week"}
                <div class="grid grid-cols-1 gap-px bg-border/60 md:grid-cols-7">
                    {#each weekCells as cell (cell.dateKey)}
                        {@const dayEvents = eventsByDate[cell.dateKey] ?? []}
                        {@const isSelected = cell.dateKey === selectedDateKey}
                        <div
                            class={cn(
                                "bg-background/85 relative min-h-[160px] p-2.5 transition-colors md:min-h-[480px] xl:min-h-[560px]",
                                cell.isToday && "bg-primary/5",
                                isSelected && "ring-primary/80 ring-1 ring-inset"
                            )}>
                            <button
                                type="button"
                                aria-label={`Select ${cell.dateKey}`}
                                onclick={() => selectDay(cell)}
                                class="focus-visible:ring-primary/70 absolute inset-0 z-0 cursor-pointer focus-visible:ring-2 focus-visible:outline-none">
                            </button>
                            <div class="border-border/60 pointer-events-none relative z-10 mb-2.5 flex items-center justify-between border-b pb-2">
                                <span class="text-xs font-bold uppercase tracking-wide text-muted-foreground">
                                    {shortDayFormat.format(
                                        parseDate(cell.dateKey).toDate(getLocalTimeZone())
                                    )}
                                </span>
                                {#if cell.isToday}
                                    <span class="bg-primary text-primary-foreground rounded px-1.5 py-0.5 text-[10px] font-bold">
                                        TODAY
                                    </span>
                                {/if}
                            </div>
                            {#if dayEvents.length === 0}
                                <p class="text-muted-foreground/60 py-4 text-center text-xs">
                                    No releases
                                </p>
                            {:else}
                                <div class="relative z-10 space-y-1.5">
                                    {#each dayEvents as ev (ev.id)}
                                        {@const style = pillStyle(ev)}
                                        {@const href = itemHref(ev)}
                                        <div
                                            class={cn(
                                                "relative overflow-hidden rounded-md border p-2.5 pl-3 text-sm transition-colors",
                                                style.box
                                            )}>
                                            <span
                                                class={cn(
                                                    "absolute inset-y-0 left-0 w-[3px]",
                                                    style.bar
                                                )}></span>
                                            {#if href}
                                                <a {href} class="font-semibold hover:underline block truncate no-underline">
                                                    {ev.showTitle}
                                                </a>
                                            {:else}
                                                <div class="truncate font-semibold">{ev.showTitle}</div>
                                            {/if}
                                            <div class="mt-0.5 truncate text-xs opacity-90">
                                                {ev.subtitle}
                                            </div>
                                        </div>
                                    {/each}
                                </div>
                            {/if}
                        </div>
                    {/each}
                </div>
            {:else}
                <!-- Agenda View -->
                <div class="divide-border/60 divide-y">
                    {#if agendaDateKeys.length === 0}
                        <div class="text-muted-foreground p-10 text-center text-sm">
                            No releases match the current filters for this month.
                        </div>
                    {:else}
                        {#each agendaDateKeys as dateKey (dateKey)}
                            {@const dayEvents = eventsByDate[dateKey] ?? []}
                            {@const isToday = dateKey === todayKey}
                            <div
                                class={cn(
                                    "p-3.5 sm:p-4",
                                    isToday && "bg-primary/5"
                                )}>
                                <div class="mb-3 flex items-center justify-between gap-2">
                                    <button
                                        type="button"
                                        onclick={() => (selectedDateKey = dateKey)}
                                        class={cn(
                                            "text-base font-bold hover:underline",
                                            isToday ? "text-primary" : "text-foreground"
                                        )}>
                                        {formatAgendaDayHeading(dateKey)}
                                    </button>
                                    <span class="text-muted-foreground text-sm tabular-nums">
                                        {dayEvents.length} {dayEvents.length === 1 ? "release" : "releases"}
                                    </span>
                                </div>
                                <div class="grid grid-cols-1 gap-2.5 md:grid-cols-2 2xl:grid-cols-3">
                                    {#each dayEvents as ev (ev.id)}
                                        {@render releaseCard(ev, false)}
                                    {/each}
                                </div>
                            </div>
                        {/each}
                    {/if}
                </div>
            {/if}
        </section>

        <!-- RIGHT: Selected Day Inspector Panel -->
        <aside class="border-border/70 bg-card/70 rounded-xl border p-4 lg:sticky lg:top-20">
            <div class="border-border/70 border-b pb-3">
                <p class="text-primary text-xs font-bold uppercase tracking-wider">
                    Selected Day
                </p>
                <div class="mt-0.5 flex items-center justify-between gap-2">
                    <h2 class="text-foreground text-xl font-bold">{selectedDayLabel}</h2>
                    {#if selectedDateKey !== todayKey}
                        <button
                            type="button"
                            onclick={jumpToToday}
                            class="text-muted-foreground hover:text-foreground text-sm underline">
                            Back to today
                        </button>
                    {/if}
                </div>
                <p class="text-muted-foreground mt-0.5 text-sm">{selectedDaySummary}</p>
            </div>

            {#if selectedDayEvents.length === 0}
                <div class="py-8 text-center">
                    <CalendarDays class="text-muted-foreground/50 mx-auto mb-2 h-8 w-8" />
                    <p class="text-muted-foreground text-sm">
                        No releases match filters on this day.
                    </p>
                    {#if nextVisibleReleaseKey}
                        <Button
                            variant="outline"
                            size="sm"
                            onclick={() => jumpToDate(nextVisibleReleaseKey)}
                            class="mt-3 gap-1.5 text-xs">
                            <Sparkles class="h-3.5 w-3.5" />
                            Jump to {nextVisibleReleaseKey}
                        </Button>
                    {/if}
                </div>
            {:else}
                <div class="mt-3 max-h-[540px] space-y-2.5 overflow-y-auto pr-0.5 lg:max-h-[calc(100vh-18rem)]">
                    {#each selectedDayEvents as ev (ev.id)}
                        {@render releaseCard(ev, true)}
                    {/each}
                </div>
            {/if}

            <!-- Color & Status Key -->
            <div class="border-border/70 bg-background/60 mt-4 rounded-lg border p-3.5">
                <p class="text-muted-foreground mb-2 text-xs font-bold uppercase tracking-wider">
                    Color &amp; Status Key
                </p>
                <div class="grid grid-cols-2 gap-x-3 gap-y-2 text-sm">
                    <div class="flex items-center gap-2">
                        <span class="h-2.5 w-2.5 shrink-0 rounded-full bg-emerald-400"></span>
                        <span class="text-foreground/90">Downloaded / Ready</span>
                    </div>
                    <div class="flex items-center gap-2">
                        <span class="h-2.5 w-2.5 shrink-0 rounded-full bg-sky-400"></span>
                        <span class="text-foreground/90">Upcoming Episode</span>
                    </div>
                    <div class="flex items-center gap-2">
                        <span class="h-2.5 w-2.5 shrink-0 rounded-full bg-purple-400"></span>
                        <span class="text-foreground/90">Movie Streaming</span>
                    </div>
                    <div class="flex items-center gap-2">
                        <span class="h-2.5 w-2.5 shrink-0 rounded-full bg-orange-400"></span>
                        <span class="text-foreground/90">Movie Theatrical</span>
                    </div>
                    <div class="col-span-2 flex items-center gap-2">
                        <span class="h-2.5 w-2.5 shrink-0 rounded-full bg-amber-400"></span>
                        <span class="text-amber-300">Missed (aired/streamed, needs attention)</span>
                    </div>
                </div>
            </div>
        </aside>
    </div>

    <!-- Shared Diagnosis & Timeline Dialogs for Selected Day / Agenda Actions -->
    {#if inspectTarget}
        <Diagnosis
            hideTrigger
            bind:open={diagnosisOpen}
            itemId={inspectTarget.itemId}
            itemState={inspectTarget.lastState}
            title={inspectTarget.title} />
        <ItemTimeline
            hideTrigger
            bind:open={timelineOpen}
            itemId={inspectTarget.itemId}
            indexer={inspectTarget.indexer}
            externalId={inspectTarget.externalId}
            title={inspectTarget.title} />
    {/if}
</PageShell>
