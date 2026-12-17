<script lang="ts">
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as Drawer from "#lib/components/ui/drawer/index.js";
    import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
    import * as Sheet from "#lib/components/ui/sheet/index.js";
    import { goto } from "$app/navigation";
    import { resolve } from "$app/paths";
    import LandscapeCard from "#lib/components/media/landscape-card.svelte";
    import StatusBadge from "#lib/components/media/status-badge.svelte";
    import ItemAction from "#lib/components/media/riven/item-action.svelte";
    import ItemManualScrape from "#lib/components/media/riven/item-manual-scrape.svelte";
    import { isMobile } from "#lib/stores/global.svelte.js";
    import type { EpisodeSummary } from "#lib/gql/schema.js";
    import type { MediaMetadata, Maybe } from "#lib/gql/schema.js";
    import { cn } from "#lib/utils.js";
    import { formatBytes } from "#lib/helpers.js";
    import {
        getFilesystemEntryLabel,
        type GqlEpisodeFull,
        type GqlFilesystemEntry
    } from "#lib/services/riven-media.js";
    import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
    import RefreshCw from "@lucide/svelte/icons/refresh-cw";
    import Search from "@lucide/svelte/icons/search";
    import LayoutGrid from "@lucide/svelte/icons/layout-grid";
    import List from "@lucide/svelte/icons/list";
    import PanelRight from "@lucide/svelte/icons/panel-right";
    import Ellipsis from "@lucide/svelte/icons/ellipsis";
    import Stethoscope from "@lucide/svelte/icons/stethoscope";
    import HeartPulse from "@lucide/svelte/icons/heart-pulse";
    import Ban from "@lucide/svelte/icons/ban";
    import Download from "@lucide/svelte/icons/download";
    import Trash2 from "@lucide/svelte/icons/trash-2";
    import Hint from "#lib/components/hint.svelte";
    import { page } from "$app/state";
    import { can } from "#lib/permissions.js";
    import { Checkbox } from "#lib/components/ui/checkbox/index.js";
    import SelectionBar from "#lib/components/selection-bar.svelte";
    import { ItemStore } from "#lib/stores/library-items.svelte.js";
    import ListChecks from "@lucide/svelte/icons/list-checks";
    import BlacklistLink from "#lib/components/media/riven/blacklist-link.svelte";
    import Diagnosis from "#lib/components/media/riven/diagnosis.svelte";
    import HealthCheck from "#lib/components/media/riven/health-check.svelte";
    import { itemMayHaveFiles } from "#lib/utils/item-health.js";
    import * as Table from "#lib/components/ui/table/index.js";
    import ChevronLeft from "@lucide/svelte/icons/chevron-left";
    import ChevronRight from "@lucide/svelte/icons/chevron-right";

    interface Props {
        episodes: EpisodeSummary[];
        selectedSeason?: string;
        selectedEpisode?: string;
        showTitle?: string | null;
        stateByEpisodeNumber: Map<number, Pick<GqlEpisodeFull, "id" | "episodeNumber" | "state">>;
        detailsByEpisodeNumber: Map<number, GqlEpisodeFull>;
        onDeleteFilesystemEntry: (id: number, label: string) => void | Promise<void>;
        onBlacklistFilesystemEntry: (id: number, label: string) => void | Promise<void>;
        onItemActionSuccess?: () => void | Promise<void>;
        /** Mirrors the open episode into the URL. `push` is true when opening from closed. */
        onSelectEpisode?: (episodeNumber: number | null, push: boolean) => void;
        /** The show's own riven item id / external (TMDB or TVDB) id — manual
         * scrape resolves the episode target itself, so these are the show's
         * identity, not any particular episode's. */
        showItemId?: string | null;
        showExternalId?: string;
        /** Selection shared with the season tiles, so ticking a season selects its episodes. */
        store?: ItemStore;
    }

    let {
        episodes,
        selectedSeason,
        selectedEpisode,
        showTitle,
        stateByEpisodeNumber,
        detailsByEpisodeNumber,
        onDeleteFilesystemEntry,
        onBlacklistFilesystemEntry,
        onItemActionSuccess,
        onSelectEpisode,
        showItemId = null,
        showExternalId = "",
        store = new ItemStore()
    }: Props = $props();

    let openEpisodeNumber = $derived<number | null>(
        selectedEpisode ? Number(selectedEpisode) : null
    );

    const selectedEpisodes = $derived.by(() =>
        episodes.filter((episode) => episode.seasonNumber?.toString() === selectedSeason)
    );

    // Bulk selection over episodes, by riven item id (shared with the season
    // tiles, so it can span seasons). Episodes the show doesn't track yet have
    // no id and can't be selected.
    const canSelect = $derived(
        (["RESET_ITEMS", "RETRY_ITEMS", "PAUSE_ITEMS", "DELETE_ITEMS"] as const).some((c) =>
            can(page.data.permissions, c)
        )
    );
    const canScrape = $derived(can(page.data.permissions, "SCRAPE_ITEMS"));
    const canRetry = $derived(can(page.data.permissions, "RETRY_ITEMS"));
    const canDelete = $derived(can(page.data.permissions, "DELETE_ITEMS"));

    let scrapeTarget = $state<EpisodeSummary[][number] | null>(null);
    let scrapeOpen = $state(false);
    let diagnosisTarget = $state<{
        itemId: number;
        itemState: string | null | undefined;
        title: string;
    } | null>(null);
    let diagnosisOpen = $state(false);
    let healthCheckTarget = $state<{
        itemId: number;
        title: string;
    } | null>(null);
    let healthCheckOpen = $state(false);

    function handleRowClick(e: MouseEvent, episode: EpisodeSummary[][number]) {
        const target = e.target as HTMLElement | null;
        if (target?.closest('button, a, [role="checkbox"], [role="menuitem"]')) return;
        const id = episodeId(episode);
        if (canSelect && id !== null) {
            store.toggle(id);
        } else {
            setEpisodeOpen(episode.number, true);
        }
    }

    function handleRowKeydown(e: KeyboardEvent, episode: EpisodeSummary[][number]) {
        if (e.key !== "Enter" && e.key !== " ") return;
        const target = e.target as HTMLElement | null;
        if (target?.closest('button, a, [role="checkbox"], [role="menuitem"]')) return;
        e.preventDefault();
        const id = episodeId(episode);
        if (canSelect && id !== null) {
            store.toggle(id);
        } else {
            setEpisodeOpen(episode.number, true);
        }
    }

    function openBlacklist(itemId: number, title: string) {
        const params = new URLSearchParams({ item: String(itemId), title });
        void goto(`${resolve("/(protected)/blacklist")}?${params}`);
    }
    const episodeId = (episode: EpisodeSummary[][number]): number | null =>
        stateByEpisodeNumber.get(episode.number ?? 0)?.id ?? null;
    const seasonIds = $derived(
        selectedEpisodes.map(episodeId).filter((id): id is number => id !== null)
    );
    const seasonSelected = $derived(seasonIds.length > 0 && seasonIds.every((id) => store.has(id)));

    function toggleSeason() {
        if (seasonSelected) store.removeMany(seasonIds);
        else store.addMany(seasonIds);
    }

    // Grid ("boxes") or list (table) — remembered in the browser.
    type EpisodeView = "grid" | "list";
    const VIEW_KEY = "riven.episodes.view";
    let view = $state<EpisodeView>(loadView());

    function loadView(): EpisodeView {
        if (typeof localStorage === "undefined") return "grid";
        return localStorage.getItem(VIEW_KEY) === "list" ? "list" : "grid";
    }

    function setView(next: EpisodeView) {
        view = next;
        try {
            localStorage.setItem(VIEW_KEY, next);
        } catch {
            // Storage unavailable: the choice just won't persist.
        }
    }

    const SHEET_WIDTH_KEY = "riven.episodes.sheetWidth";
    const DEFAULT_SHEET_WIDTH = 736;
    const MIN_SHEET_WIDTH = 400;

    function clampSheetWidth(width: number): number {
        const max = typeof window !== "undefined" ? Math.max(MIN_SHEET_WIDTH, window.innerWidth - 16) : 1200;
        return Math.round(Math.min(max, Math.max(MIN_SHEET_WIDTH, width)));
    }

    function loadSheetWidth(): number {
        if (typeof localStorage === "undefined") return DEFAULT_SHEET_WIDTH;
        const stored = Number(localStorage.getItem(SHEET_WIDTH_KEY));
        return Number.isFinite(stored) && stored >= MIN_SHEET_WIDTH
            ? clampSheetWidth(stored)
            : DEFAULT_SHEET_WIDTH;
    }

    function saveSheetWidth(width: number) {
        try {
            localStorage.setItem(SHEET_WIDTH_KEY, String(width));
        } catch {
            // Storage unavailable
        }
    }

    let sheetWidth = $state(loadSheetWidth());
    let isResizingSheet = $state(false);

    function startSheetResize(e: PointerEvent) {
        e.preventDefault();
        const target = e.currentTarget as HTMLElement;
        target.setPointerCapture(e.pointerId);
        isResizingSheet = true;
    }

    function moveSheetResize(e: PointerEvent) {
        if (!isResizingSheet) return;
        sheetWidth = clampSheetWidth(window.innerWidth - e.clientX);
    }

    function endSheetResize(e: PointerEvent) {
        if (!isResizingSheet) return;
        isResizingSheet = false;
        const target = e.currentTarget as HTMLElement;
        if (target.hasPointerCapture(e.pointerId)) {
            target.releasePointerCapture(e.pointerId);
        }
        saveSheetWidth(sheetWidth);
    }

    function handleSheetResizeKeydown(e: KeyboardEvent) {
        if (e.key === "ArrowLeft") {
            e.preventDefault();
            sheetWidth = clampSheetWidth(sheetWidth + 32);
            saveSheetWidth(sheetWidth);
        } else if (e.key === "ArrowRight") {
            e.preventDefault();
            sheetWidth = clampSheetWidth(sheetWidth - 32);
            saveSheetWidth(sheetWidth);
        }
    }

    let selectedVersionIdxByEpisode = $state<Record<number, number>>({});

    function getEpisodeEntries(rivenEpisode: GqlEpisodeFull | undefined): GqlFilesystemEntry[] {
        return rivenEpisode?.filesystemEntries?.length
            ? rivenEpisode.filesystemEntries
            : rivenEpisode?.filesystemEntry
              ? [rivenEpisode.filesystemEntry]
              : [];
    }

    function setEpisodeOpen(episodeNumber: number | null | undefined, open: boolean) {
        if (episodeNumber == null) return;
        // A sheet closing because we just switched to its neighbour must not wipe
        // the neighbour's URL: only the episode that is currently open may close.
        if (!open && openEpisodeNumber !== episodeNumber) return;
        const wasClosed = openEpisodeNumber === null;
        openEpisodeNumber = open ? episodeNumber : null;
        onSelectEpisode?.(openEpisodeNumber, open && wasClosed);
    }

    /** Jump straight to a neighbouring episode without closing and reopening. */
    function goToEpisode(episodeNumber: number | null | undefined) {
        if (episodeNumber == null) return;
        openEpisodeNumber = episodeNumber;
        onSelectEpisode?.(episodeNumber, false);
    }

    function getFsLabel(
        entry: GqlFilesystemEntry | undefined,
        episodeNumber: number | null | undefined
    ) {
        return getFilesystemEntryLabel(entry, episodeNumber ? `Episode ${episodeNumber}` : "Episode");
    }
</script>

{#snippet selectBox(episode: EpisodeSummary[][number], class_: string)}
    {@const id = episodeId(episode)}
    {#if canSelect && id !== null}
        <Checkbox
            class={class_}
            aria-label="Select episode {episode.number}"
            checked={store.has(id)}
            onCheckedChange={() => store.toggle(id)} />
    {/if}
{/snippet}

{#snippet episodeTrigger(
    episode: EpisodeSummary[][number],
    rivenEpisode: GqlEpisodeFull | undefined
)}
    <LandscapeCard
        title={episode.name}
        episodeNumber={episode.number ?? undefined}
        image={episode.image}
        overview={episode.overview}
        class="h-full transition-transform duration-300 group-hover:scale-[1.01] group-hover:shadow-lg">
        {#snippet topRight()}
            {#if rivenEpisode?.state}
                <StatusBadge state={rivenEpisode.state} expandOnHover />
            {/if}
        {/snippet}
        {#snippet meta()}
            <span
                class="border-border/60 bg-background/60 text-muted-foreground rounded-xl border px-2 py-0.5 text-sm backdrop-blur-sm"
                >{episode.aired}</span>
            {#if episode.runtime}
                <span
                    class="border-border/60 bg-background/60 text-muted-foreground rounded-xl border px-2 py-0.5 text-sm backdrop-blur-sm"
                    >{episode.runtime} min</span>
            {/if}
        {/snippet}
    </LandscapeCard>
{/snippet}

{#snippet episodeNav(episode: EpisodeSummary[][number])}
    {const index = $derived(selectedEpisodes.findIndex((e) => e.id === episode.id))}
    {const previous = $derived(index > 0 ? selectedEpisodes[index - 1] : undefined)}
    {const next = $derived(
        index >= 0 && index < selectedEpisodes.length - 1 ? selectedEpisodes[index + 1] : undefined
    )}
    {#if previous || next}
        <nav
            aria-label="Episodes"
            class="border-border/60 bg-muted/20 flex shrink-0 items-center justify-between gap-2 border-b px-4 py-2 sm:px-6">
            {#if previous}
                <button
                    type="button"
                    onclick={() => goToEpisode(previous.number)}
                    class="text-muted-foreground hover:bg-accent hover:text-foreground flex min-w-0 items-center gap-1 rounded-md px-2 py-1 text-xs font-medium transition-colors">
                    <ChevronLeft class="h-3.5 w-3.5 shrink-0" />
                    <span class="truncate">{previous.number}. {previous.name}</span>
                </button>
            {:else}
                <span></span>
            {/if}
            {#if next}
                <button
                    type="button"
                    onclick={() => goToEpisode(next.number)}
                    class="text-muted-foreground hover:bg-accent hover:text-foreground flex min-w-0 items-center gap-1 rounded-md px-2 py-1 text-xs font-medium transition-colors">
                    <span class="truncate">{next.number}. {next.name}</span>
                    <ChevronRight class="h-3.5 w-3.5 shrink-0" />
                </button>
            {/if}
        </nav>
    {/if}
{/snippet}

{#snippet episodeMetadata(
    episode: EpisodeSummary[][number],
    rivenEpisode: GqlEpisodeFull | undefined
)}
    {@const episodeLabel = `${showTitle ?? "Episode"} S${episode.seasonNumber}E${episode.number}`}
    <div class="mt-2.5 flex flex-wrap items-center gap-2">
        {#if rivenEpisode?.state}
            <StatusBadge class="text-xs" state={rivenEpisode.state} />
        {/if}
        {#if episode.aired}
            <Badge variant="outline" class="font-mono text-xs">{episode.aired}</Badge>
        {/if}
        {#if episode.runtime}
            <Badge variant="outline" class="font-mono text-xs">{episode.runtime} min</Badge>
        {/if}
    </div>

    <div class="mt-3 flex flex-wrap items-center gap-2">
        {#if episode.number != null && showExternalId}
            <ItemManualScrape
                size="sm"
                variant="outline"
                class="border-border text-muted-foreground hover:bg-muted hover:text-foreground h-8 gap-1.5 bg-transparent px-3 text-xs"
                title={episode.name}
                itemId={showItemId}
                externalId={showExternalId}
                mediaType="tv"
                seasonNumber={episode.seasonNumber}
                episodeNumber={episode.number}>
                <Search class="h-3.5 w-3.5" />
                Manual Scrape
            </ItemManualScrape>
        {/if}
        {#if rivenEpisode?.id != null}
            <ItemAction
                kind="reset"
                size="sm"
                variant="outline"
                class="border-border text-muted-foreground hover:bg-muted hover:text-foreground h-8 gap-1.5 bg-transparent px-3 text-xs"
                title={episode.name}
                ids={[rivenEpisode.id.toString()]}
                onSuccess={onItemActionSuccess}>
                <RotateCcw class="h-3.5 w-3.5" />
                Reset
            </ItemAction>
            <ItemAction
                kind="retry"
                size="sm"
                variant="outline"
                class="border-border text-muted-foreground hover:bg-muted hover:text-foreground h-8 gap-1.5 bg-transparent px-3 text-xs"
                title={episode.name}
                ids={[rivenEpisode.id.toString()]}
                onSuccess={onItemActionSuccess}>
                <RefreshCw class="h-3.5 w-3.5" />
                Retry
            </ItemAction>
        {/if}
        <Diagnosis
            itemId={rivenEpisode?.id}
            itemState={rivenEpisode?.state}
            title={episodeLabel}
            label="Diagnosis"
            class="h-8 px-3 text-xs"
            onChanged={onItemActionSuccess} />
        <HealthCheck
            itemId={rivenEpisode?.id}
            itemState={rivenEpisode?.state}
            fileCount={rivenEpisode?.filesystemEntries?.length}
            title={episodeLabel}
            label="Check Health"
            class="h-8 px-3 text-xs"
            onChanged={onItemActionSuccess} />
        <BlacklistLink
            itemId={rivenEpisode?.id}
            title={episodeLabel}
            label="Manage Blacklist"
            class="h-8 px-3 text-xs" />
    </div>
{/snippet}

{#snippet fileDetails(
    allEntries: GqlFilesystemEntry[],
    selectedIdx: number,
    fallbackMeta: Maybe<MediaMetadata> | undefined,
    episodeNumber: number | null | undefined,
    onSelectIdx: (idx: number) => void
)}
    {const fs = $derived(allEntries[selectedIdx] ?? allEntries[0])}
    {const meta = $derived(fs?.mediaMetadata ?? fallbackMeta)}
    <section class="flex flex-col gap-3">
        <div class="flex items-center justify-between gap-3">
            <div class="flex items-center gap-2.5">
                <div
                    class="bg-primary h-5 w-1 rounded-full shadow-[0_0_10px_color-mix(in_oklab,var(--primary)_50%,transparent)]">
                </div>
                <h2 class="text-foreground text-lg font-bold tracking-tight">
                    File Details
                </h2>
            </div>
            {#if allEntries.length > 1}
                <select
                    aria-label="Select file version"
                    value={selectedIdx}
                    onchange={(e) => onSelectIdx(Number(e.currentTarget.value))}
                    class="border-border bg-muted/50 text-foreground rounded-lg border px-2.5 py-1 font-mono text-xs">
                    {#each allEntries as entry, i (entry.id)}
                        <option value={i}>{getFsLabel(entry, episodeNumber)}</option>
                    {/each}
                </select>
            {/if}
        </div>

        <div class="border-border/60 bg-card/50 flex flex-col gap-4 rounded-xl border p-4 sm:p-5">
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
                {#if meta?.video}
                    <div class="flex flex-col gap-1.5">
                        <span
                            class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                            Video
                        </span>
                        <div class="flex flex-wrap gap-1.5">
                            {#if meta.video.resolutionWidth && meta.video.resolutionHeight}
                                <Badge variant="outline" class="font-mono text-xs">
                                    {meta.video.resolutionWidth}x{meta.video.resolutionHeight}
                                </Badge>
                            {/if}
                            {#if meta.video.codec}
                                <Badge variant="outline" class="font-mono text-xs"
                                    >{meta.video.codec}</Badge>
                            {/if}
                            {#if meta.video.bitDepth}
                                <Badge variant="outline" class="font-mono text-xs">
                                    {meta.video.bitDepth}-bit
                                </Badge>
                            {/if}
                            {#if meta.video.hdrType}
                                <Badge variant="outline" class="font-mono text-xs"
                                    >{meta.video.hdrType}</Badge>
                            {/if}
                            {#if meta.video.frameRate}
                                <Badge variant="outline" class="font-mono text-xs">
                                    {meta.video.frameRate} FPS
                                </Badge>
                            {/if}
                        </div>
                    </div>
                {/if}

                {#if meta?.audioTracks?.length}
                    <div class="flex flex-col gap-1.5">
                        <span
                            class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                            Audio
                        </span>
                        <div class="flex flex-wrap gap-1.5">
                            {#each meta.audioTracks as track, i (i)}
                                <Badge variant="outline" class="font-mono text-xs">
                                    {track.codec}{track.channels
                                        ? track.channels === 8
                                            ? " 7.1"
                                            : track.channels === 6
                                              ? " 5.1"
                                              : ` ${track.channels}ch`
                                        : ""}{track.language
                                        ? ` (${track.language.toUpperCase()})`
                                        : ""}
                                </Badge>
                            {/each}
                        </div>
                    </div>
                {/if}

                {#if meta?.subtitleTracks?.length}
                    <div class="flex flex-col gap-1.5">
                        <span
                            class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                            Subtitles
                        </span>
                        <div class="flex flex-wrap gap-1.5">
                            {#each meta.subtitleTracks as track, i (i)}
                                <Badge variant="outline" class="font-mono text-xs">
                                    {track.language ? track.language.toUpperCase() : "Unknown"}
                                </Badge>
                            {/each}
                        </div>
                    </div>
                {/if}

                {#if meta?.qualitySource || meta?.isRemux || meta?.isProper || meta?.isRepack}
                    <div class="flex flex-col gap-1.5">
                        <span
                            class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                            Source
                        </span>
                        <div class="flex flex-wrap gap-1.5">
                            {#if meta?.qualitySource}
                                <Badge variant="outline" class="font-mono text-xs"
                                    >{meta.qualitySource}</Badge>
                            {/if}
                            {#if meta?.isRemux}
                                <Badge variant="outline" class="font-mono text-xs">REMUX</Badge>
                            {/if}
                            {#if meta?.isProper}
                                <Badge variant="outline" class="font-mono text-xs">PROPER</Badge>
                            {/if}
                            {#if meta?.isRepack}
                                <Badge variant="outline" class="font-mono text-xs">REPACK</Badge>
                            {/if}
                        </div>
                    </div>
                {/if}

                {#if fs?.fileSize || meta?.bitrate || meta?.duration}
                    <div class="flex flex-col gap-1.5">
                        <span
                            class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                            Metrics
                        </span>
                        <div class="flex flex-wrap gap-3 text-xs">
                            {#if fs?.fileSize}
                                <span class="font-mono">{formatBytes(fs.fileSize)}</span>
                            {/if}
                            {#if meta?.bitrate}
                                <span class="text-muted-foreground font-mono">
                                    {Math.round(meta.bitrate / 1000000)} Mbps
                                </span>
                            {/if}
                            {#if meta?.duration}
                                <span class="text-muted-foreground font-mono">
                                    {Math.floor(meta.duration / 60)}m {meta.duration % 60}s
                                </span>
                            {/if}
                        </div>
                    </div>
                {/if}

                {#if meta?.containerFormat?.length}
                    <div class="flex flex-col gap-1.5">
                        <span
                            class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                            Container
                        </span>
                        <div class="flex flex-wrap gap-1.5">
                            {#each meta.containerFormat as fmt (fmt)}
                                <Badge variant="outline" class="font-mono text-xs">{fmt}</Badge>
                            {/each}
                        </div>
                    </div>
                {/if}

                {#if fs?.provider || fs?.plugin}
                    <div class="flex flex-col gap-1.5">
                        <span
                            class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                            Provider
                        </span>
                        <div class="flex flex-wrap gap-1.5">
                            {#if fs?.provider}
                                <Badge variant="outline" class="font-mono text-xs"
                                    >{fs.provider}</Badge>
                            {/if}
                            {#if fs?.plugin && fs.plugin.toLowerCase() !== fs.provider?.toLowerCase()}
                                <Badge variant="outline" class="font-mono text-xs"
                                    >{fs.plugin}</Badge>
                            {/if}
                        </div>
                    </div>
                {/if}
            </div>

            {#if meta?.filename || fs?.originalFilename || fs?.path}
                <div class="border-border/60 flex flex-col gap-3 border-t pt-4">
                    {#if meta?.filename || fs?.originalFilename}
                        <div>
                            <p
                                class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                                Filename
                            </p>
                            <p class="text-foreground/90 mt-1 font-mono text-xs break-all">
                                {meta?.filename ?? fs?.originalFilename}
                            </p>
                        </div>
                    {/if}
                    {#if fs?.path}
                        <div>
                            <p
                                class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                                Path
                            </p>
                            <p class="text-muted-foreground mt-1 font-mono text-xs break-all">
                                {fs.path}
                            </p>
                        </div>
                    {/if}
                </div>
            {/if}

            {#if fs?.id}
                <div class="border-border/60 flex flex-wrap items-center gap-2 border-t pt-4">
                    <!-- `?download=1` for Content-Disposition; see the movie page. -->
                    <a
                        href={`/media/${fs.id}?download=1`}
                        download={fs.originalFilename ?? ""}
                        rel="external"
                        class="border-border bg-secondary/50 text-foreground hover:bg-accent inline-flex h-8 items-center gap-1.5 rounded-md border px-3 text-xs font-medium transition-colors">
                        <Download class="h-3.5 w-3.5" />
                        Download
                    </a>
                    <button
                        type="button"
                        class="border-destructive/30 text-destructive/80 hover:border-destructive/70 hover:bg-destructive/10 hover:text-destructive inline-flex h-8 items-center gap-1.5 rounded-md border px-3 text-xs font-medium transition-colors"
                        onclick={() => {
                            if (fs.id == null) return;
                            if (episodeNumber != null) selectedVersionIdxByEpisode[episodeNumber] = 0;
                            onDeleteFilesystemEntry(fs.id, getFsLabel(fs, episodeNumber));
                        }}>
                        <Trash2 class="h-3.5 w-3.5" />
                        Remove Version
                    </button>
                    <button
                        type="button"
                        class="border-destructive/30 text-destructive/80 hover:border-destructive/70 hover:bg-destructive/10 hover:text-destructive inline-flex h-8 items-center gap-1.5 rounded-md border px-3 text-xs font-medium transition-colors"
                        onclick={() => {
                            if (fs.id == null) return;
                            if (episodeNumber != null) selectedVersionIdxByEpisode[episodeNumber] = 0;
                            onBlacklistFilesystemEntry(fs.id, getFsLabel(fs, episodeNumber));
                        }}>
                        <Ban class="h-3.5 w-3.5" />
                        Blacklist Release
                    </button>
                </div>
            {/if}
        </div>
    </section>
{/snippet}

{#snippet episodeBody(
    episode: EpisodeSummary[][number],
    rivenEpisode: GqlEpisodeFull | undefined
)}
    <div class="flex flex-1 flex-col gap-6 overflow-y-auto px-4 py-5 pb-8 sm:px-6">
        {#if episode.image}
            <div
                class="border-border relative w-full shrink-0 overflow-hidden rounded-xl border shadow-md">
                <img
                    alt={episode.name}
                    class="aspect-video w-full object-cover"
                    src={episode.image}
                    loading="lazy" />
            </div>
        {/if}

        {#if episode.overview}
            <p class="text-muted-foreground text-sm leading-relaxed sm:text-base">
                {episode.overview}
            </p>
        {/if}

        {#if getEpisodeEntries(rivenEpisode).length > 0 || rivenEpisode?.filesystemEntry?.mediaMetadata}
            {const allEntries = $derived(getEpisodeEntries(rivenEpisode))}
            {const selectedIdx = $derived(Math.min(
                selectedVersionIdxByEpisode[episode.number ?? -1] ?? 0,
                Math.max(allEntries.length - 1, 0)
            ))}
            {@render fileDetails(
                allEntries,
                selectedIdx,
                rivenEpisode?.filesystemEntry?.mediaMetadata,
                episode.number,
                (idx) => {
                    if (episode.number != null) selectedVersionIdxByEpisode[episode.number] = idx;
                }
            )}
        {/if}
    </div>
{/snippet}

{#snippet episodeActionsMenu(
    episode: EpisodeSummary[][number],
    rivenEpisode: Pick<GqlEpisodeFull, "id" | "episodeNumber" | "state"> | undefined
)}
    {@const episodeLabel = `${showTitle ?? "Episode"} S${episode.seasonNumber}E${episode.number}`}
    {@const showScrape = episode.number != null && Boolean(showExternalId) && canScrape}
    {@const showDiagnosis =
        rivenEpisode?.id != null &&
        canRetry &&
        rivenEpisode.state?.toLowerCase() !== "completed"}
    {@const showHealthCheck =
        rivenEpisode?.id != null &&
        canScrape &&
        itemMayHaveFiles(rivenEpisode.state)}
    {@const showBlacklist = rivenEpisode?.id != null && canDelete}
    <DropdownMenu.Root>
        <DropdownMenu.Trigger>
            {#snippet child({ props })}
                <Button
                    {...props}
                    variant="ghost"
                    size="icon-sm"
                    aria-label="Actions for {episode.name}"
                    class="text-muted-foreground hover:text-foreground h-8 w-8">
                    <Ellipsis class="h-4 w-4" />
                </Button>
            {/snippet}
        </DropdownMenu.Trigger>
        <DropdownMenu.Content align="end" class="w-48">
            <DropdownMenu.Item onclick={() => setEpisodeOpen(episode.number, true)}>
                <PanelRight class="mr-2 h-4 w-4" />
                Details
            </DropdownMenu.Item>
            {#if showScrape}
                <DropdownMenu.Item
                    onclick={() => {
                        scrapeTarget = episode;
                        scrapeOpen = true;
                    }}>
                    <Search class="mr-2 h-4 w-4" />
                    Manual Scrape
                </DropdownMenu.Item>
            {/if}
            {#if showDiagnosis && rivenEpisode?.id != null}
                <DropdownMenu.Item
                    onclick={() => {
                        diagnosisTarget = {
                            itemId: rivenEpisode.id,
                            itemState: rivenEpisode.state,
                            title: episodeLabel
                        };
                        diagnosisOpen = true;
                    }}>
                    <Stethoscope class="mr-2 h-4 w-4" />
                    Diagnosis
                </DropdownMenu.Item>
            {/if}
            {#if showHealthCheck && rivenEpisode?.id != null}
                <DropdownMenu.Item
                    onclick={() => {
                        healthCheckTarget = {
                            itemId: rivenEpisode.id,
                            title: episodeLabel
                        };
                        healthCheckOpen = true;
                    }}>
                    <HeartPulse class="mr-2 h-4 w-4" />
                    Check Health
                </DropdownMenu.Item>
            {/if}
            {#if showBlacklist && rivenEpisode?.id != null}
                <DropdownMenu.Item onclick={() => openBlacklist(rivenEpisode.id, episodeLabel)}>
                    <Ban class="mr-2 h-4 w-4" />
                    Manage Blacklist
                </DropdownMenu.Item>
            {/if}
        </DropdownMenu.Content>
    </DropdownMenu.Root>
{/snippet}

{#snippet episodePanel(
    episode: EpisodeSummary[][number],
    rivenEpisode: GqlEpisodeFull | undefined,
    detailedEpisode: GqlEpisodeFull | undefined,
    withTrigger: boolean
)}
    {#if isMobile.current}
        <Drawer.Root
            direction="bottom"
            open={openEpisodeNumber === episode.number}
            onOpenChange={(open) => setEpisodeOpen(episode.number, open)}>
            {#if withTrigger}
                <Drawer.Trigger class="group w-full text-left">
                    {@render episodeTrigger(episode, rivenEpisode)}
                </Drawer.Trigger>
            {/if}
            <Drawer.Content class="max-h-[85vh] overflow-hidden outline-none">
                <div class="mx-auto flex min-h-0 w-full max-w-4xl flex-1 flex-col">
                    <Drawer.Header class="border-border/60 shrink-0 border-b px-4 pt-3 pb-4 text-left">
                        <p class="text-primary font-mono text-xs font-semibold tracking-wider uppercase">
                            {showTitle ? `${showTitle} · ` : ""}S{episode.seasonNumber}E{episode.number}
                        </p>
                        <Drawer.Title class="text-foreground mt-1 text-xl font-bold tracking-tight">
                            {episode.name}
                        </Drawer.Title>
                        {@render episodeMetadata(episode, rivenEpisode)}
                    </Drawer.Header>
                    {@render episodeNav(episode)}
                    {@render episodeBody(episode, detailedEpisode)}
                </div>
            </Drawer.Content>
        </Drawer.Root>
    {:else}
        <Sheet.Root
            open={openEpisodeNumber === episode.number}
            onOpenChange={(open: boolean) => setEpisodeOpen(episode.number, open)}>
            {#if withTrigger}
                <Sheet.Trigger class="group w-full text-left">
                    {@render episodeTrigger(episode, rivenEpisode)}
                </Sheet.Trigger>
            {/if}
            <Sheet.Content
                side="right"
                style="width: min(calc(100vw - 1rem), {sheetWidth}px); max-width: min(calc(100vw - 1rem), {sheetWidth}px);"
                class={cn(
                    "data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[side=right]:data-[state=open]:slide-in-from-right-10 data-[state=closed]:animate-out data-[state=closed]:fade-out-0 data-[side=right]:data-[state=closed]:slide-out-to-right-10 border-border bg-popover/95 text-popover-foreground flex h-full w-full flex-col gap-0 overflow-hidden border-l p-0 backdrop-blur-2xl duration-300 ease-out",
                    isResizingSheet && "select-none"
                )}>
                <!-- Resize grab handle -->
                <button
                    type="button"
                    aria-label="Resize episode details panel"
                    title="Drag to resize · Double-click to reset"
                    onpointerdown={startSheetResize}
                    onpointermove={moveSheetResize}
                    onpointerup={endSheetResize}
                    onpointercancel={endSheetResize}
                    ondblclick={() => {
                        sheetWidth = DEFAULT_SHEET_WIDTH;
                        saveSheetWidth(sheetWidth);
                    }}
                    onkeydown={handleSheetResizeKeydown}
                    class="group absolute inset-y-0 left-0 z-20 flex w-3 cursor-col-resize touch-none items-center justify-center border-0 bg-transparent p-0 outline-none select-none">
                    <span
                        class={cn(
                            "h-12 w-1 rounded-full transition-all",
                            isResizingSheet
                                ? "bg-primary h-16 w-1.5"
                                : "bg-border group-hover:bg-primary/80 group-focus-visible:bg-primary group-hover:h-16"
                        )}>
                    </span>
                </button>
                <Sheet.Header class="border-border/60 shrink-0 border-b px-6 pt-6 pb-4 pr-12 text-left">
                    <p class="text-primary font-mono text-xs font-semibold tracking-wider uppercase">
                        {showTitle ? `${showTitle} · ` : ""}S{episode.seasonNumber}E{episode.number}
                    </p>
                    <Sheet.Title class="text-foreground mt-1 text-2xl font-bold tracking-tight">
                        {episode.name}
                    </Sheet.Title>
                    {@render episodeMetadata(episode, rivenEpisode)}
                </Sheet.Header>
                {@render episodeNav(episode)}
                {@render episodeBody(episode, detailedEpisode)}
            </Sheet.Content>
        </Sheet.Root>
    {/if}
{/snippet}

<div class="mb-3 flex items-center justify-end gap-2">
    {#if canSelect && seasonIds.length > 0}
        <Hint label="Select every episode in this season, to reset, retry, pause or remove them together">
            <button
                type="button"
                onclick={toggleSeason}
                class="text-muted-foreground hover:text-foreground inline-flex items-center gap-1.5 rounded-md border px-2 py-1 text-sm transition-colors">
                <ListChecks class="h-4 w-4" />
                {seasonSelected ? "Deselect season" : "Select season"}
            </button>
        </Hint>
    {/if}
    <div class="bg-muted/40 inline-flex rounded-md border p-0.5">
        <Hint label="Grid view — episodes as cards">
            <button
                type="button"
                aria-pressed={view === "grid"}
                aria-label="Grid view"
                onclick={() => setView("grid")}
                class={cn(
                    "rounded px-2 py-1 transition-colors",
                    view === "grid"
                        ? "bg-background text-foreground shadow-sm"
                        : "text-muted-foreground hover:text-foreground"
                )}>
                <LayoutGrid class="h-4 w-4" />
            </button>
        </Hint>
        <Hint label="List view — episodes as a table with more detail">
            <button
                type="button"
                aria-pressed={view === "list"}
                aria-label="List view"
                onclick={() => setView("list")}
                class={cn(
                    "rounded px-2 py-1 transition-colors",
                    view === "list"
                        ? "bg-background text-foreground shadow-sm"
                        : "text-muted-foreground hover:text-foreground"
                )}>
                <List class="h-4 w-4" />
            </button>
        </Hint>
    </div>
</div>

{#if view === "grid"}
    <div class="grid grid-cols-1 gap-4 md:grid-cols-2 md:gap-6 xl:grid-cols-3 2xl:grid-cols-4">
        {#each selectedEpisodes as episode (episode.id)}
            {const rivenEpisode = $derived(stateByEpisodeNumber.get(episode.number ?? 0))}
            {const detailedEpisode = $derived(detailsByEpisodeNumber.get(episode.number ?? 0))}
            <div class="relative">
                {@render episodePanel(episode, rivenEpisode, detailedEpisode, true)}
                {@render selectBox(episode, "absolute top-3 left-3 z-10 h-5 w-5 bg-black/50 backdrop-blur-sm")}
            </div>
        {/each}
    </div>
{:else}
    <div class="hidden overflow-x-auto rounded-lg border md:block">
        <Table.Root>
            <Table.Header>
                <Table.Row>
                    {#if canSelect}
                        <Table.Head class="w-8 px-2">
                            <Checkbox
                                aria-label="Select every episode in this season"
                                checked={seasonSelected}
                                disabled={seasonIds.length === 0}
                                onCheckedChange={toggleSeason} />
                        </Table.Head>
                    {/if}
                    <Table.Head class="w-10 px-2 md:w-12 md:px-4">#</Table.Head>
                    <Table.Head>Title</Table.Head>
                    <Table.Head class="hidden whitespace-nowrap md:table-cell">Aired</Table.Head>
                    <Table.Head class="hidden whitespace-nowrap md:table-cell">Runtime</Table.Head>
                    <Table.Head class="hidden md:table-cell">Status</Table.Head>
                    <Table.Head class="hidden lg:table-cell">File</Table.Head>
                    <Table.Head class="px-2 text-right md:px-4">Actions</Table.Head>
                </Table.Row>
            </Table.Header>
            <Table.Body>
                {#each selectedEpisodes as episode (episode.id)}
                    {const rivenEpisode = $derived(stateByEpisodeNumber.get(episode.number ?? 0))}
                    {const detailedEpisode = $derived(detailsByEpisodeNumber.get(episode.number ?? 0))}
                    {const entries = $derived(getEpisodeEntries(detailedEpisode))}
                    <Table.Row
                        data-state={store.has(episodeId(episode)) ? "selected" : undefined}
                        onclick={(e) => handleRowClick(e, episode)}
                        onkeydown={(e) => handleRowKeydown(e, episode)}
                        class="data-[state=selected]:bg-primary/10 cursor-pointer transition-colors select-none">
                        {#if canSelect}
                            <Table.Cell class="w-8 px-2">{@render selectBox(episode, "")}</Table.Cell>
                        {/if}
                        <Table.Cell class="text-muted-foreground px-2 font-mono text-xs md:px-4">
                            {episode.number ?? ""}
                        </Table.Cell>
                        <Table.Cell class="min-w-0 max-w-none px-2 md:max-w-72 md:min-w-40 md:px-4">
                            <div class="block w-full text-left">
                                <span class="block truncate font-medium">
                                    {episode.name}
                                </span>
                                {#if episode.overview}
                                    <span class="text-muted-foreground block truncate text-xs">
                                        {episode.overview}
                                    </span>
                                {/if}
                            </div>
                        </Table.Cell>
                        <Table.Cell
                            class="text-muted-foreground hidden font-mono text-xs whitespace-nowrap md:table-cell">
                            {episode.aired ?? "—"}
                        </Table.Cell>
                        <Table.Cell
                            class="text-muted-foreground hidden font-mono text-xs whitespace-nowrap md:table-cell">
                            {episode.runtime ? `${episode.runtime} min` : "—"}
                        </Table.Cell>
                        <Table.Cell class="hidden md:table-cell">
                            {#if rivenEpisode?.state}
                                <StatusBadge state={rivenEpisode.state} />
                            {:else}
                                <span class="text-muted-foreground text-xs">Not tracked</span>
                            {/if}
                        </Table.Cell>
                        <Table.Cell class="hidden text-xs lg:table-cell">
                            {#if entries.length}
                                <span class="block font-mono">
                                    {getFsLabel(entries[0], episode.number)}
                                    {#if entries.length > 1}
                                        <span class="text-muted-foreground">+{entries.length - 1}</span>
                                    {/if}
                                </span>
                                {#if entries[0].fileSize}
                                    <span class="text-muted-foreground font-mono">
                                        {formatBytes(entries[0].fileSize)}
                                    </span>
                                {/if}
                            {:else}
                                <span class="text-muted-foreground">—</span>
                            {/if}
                        </Table.Cell>
                        <Table.Cell class="px-2 text-right md:px-4">
                            {@render episodeActionsMenu(episode, rivenEpisode)}
                        </Table.Cell>
                    </Table.Row>
                    <!-- One panel serves both list layouts (it portals out, so the hidden table is fine). -->
                    {@render episodePanel(episode, rivenEpisode, detailedEpisode, false)}
                {/each}
            </Table.Body>
        </Table.Root>
    </div>
    <!-- Phones: a stacked card per episode, so nothing needs a sideways scroll. -->
    <ul class="divide-y rounded-lg border md:hidden">
        {#each selectedEpisodes as episode (episode.id)}
            {const rivenEpisode = $derived(stateByEpisodeNumber.get(episode.number ?? 0))}
            {const detailedEpisode = $derived(detailsByEpisodeNumber.get(episode.number ?? 0))}
            {const entries = $derived(getEpisodeEntries(detailedEpisode))}
            <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
            <li
                data-state={store.has(episodeId(episode)) ? "selected" : undefined}
                onclick={(e) => handleRowClick(e, episode)}
                onkeydown={(e) => handleRowKeydown(e, episode)}
                class="data-[state=selected]:bg-primary/10 cursor-pointer p-3 transition-colors select-none">
                <div class="flex items-start gap-3">
                    {@render selectBox(episode, "mt-0.5")}
                    <div class="flex min-w-0 flex-1 flex-col gap-2">
                        <div class="flex w-full min-w-0 items-start gap-2 text-left">
                            <span class="text-muted-foreground w-6 shrink-0 pt-0.5 font-mono text-xs">
                                {episode.number ?? ""}
                            </span>
                            <span class="min-w-0 flex-1">
                                <span class="block text-sm font-medium break-words">
                                    {episode.name}
                                </span>
                                {#if episode.overview}
                                    <span class="text-muted-foreground mt-0.5 line-clamp-2 block text-xs">
                                        {episode.overview}
                                    </span>
                                {/if}
                            </span>
                            <div class="shrink-0">
                                {@render episodeActionsMenu(episode, rivenEpisode)}
                            </div>
                        </div>
                        <div class="flex flex-wrap items-center gap-x-2 gap-y-1 pl-8">
                            {#if rivenEpisode?.state}
                                <StatusBadge state={rivenEpisode.state} />
                            {/if}
                            {#if episode.aired}
                                <span class="text-muted-foreground font-mono text-xs">
                                    {episode.aired}
                                </span>
                            {/if}
                            {#if episode.runtime}
                                <span class="text-muted-foreground font-mono text-xs">
                                    {episode.runtime} min
                                </span>
                            {/if}
                            {#if entries.length}
                                <span class="text-muted-foreground font-mono text-xs">
                                    {getFsLabel(entries[0], episode.number)}{entries[0].fileSize
                                        ? ` · ${formatBytes(entries[0].fileSize)}`
                                        : ""}{entries.length > 1 ? ` +${entries.length - 1}` : ""}
                                </span>
                            {/if}
                        </div>
                    </div>
                </div>
            </li>
        {/each}
    </ul>
{/if}

{#if scrapeTarget && scrapeTarget.number != null && showExternalId}
    <ItemManualScrape
        hideTrigger
        bind:open={scrapeOpen}
        title={scrapeTarget.name}
        itemId={showItemId}
        externalId={showExternalId}
        mediaType="tv"
        seasonNumber={scrapeTarget.seasonNumber}
        episodeNumber={scrapeTarget.number} />
{/if}

{#if diagnosisTarget}
    <Diagnosis
        hideTrigger
        bind:open={diagnosisOpen}
        itemId={diagnosisTarget.itemId}
        itemState={diagnosisTarget.itemState}
        title={diagnosisTarget.title}
        onChanged={onItemActionSuccess} />
{/if}

{#if healthCheckTarget}
    <HealthCheck
        hideTrigger
        alwaysShow
        bind:open={healthCheckOpen}
        itemId={healthCheckTarget.itemId}
        title={healthCheckTarget.title}
        onChanged={onItemActionSuccess} />
{/if}

<SelectionBar
    {store}
    noun={{ one: "episode", many: "episodes" }}
    onDone={async () => {
        await onItemActionSuccess?.();
    }} />
