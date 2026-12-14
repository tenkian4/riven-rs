<script lang="ts">
    import * as Carousel from "#lib/components/ui/carousel/index.js";
    import PortraitCard from "#lib/components/media/portrait-card.svelte";
    import StatusBadge from "#lib/components/media/status-badge.svelte";
    import { cn } from "#lib/utils.js";
    import { page } from "$app/state";
    import { can } from "#lib/permissions.js";
    import { Checkbox } from "#lib/components/ui/checkbox/index.js";
    import type { ItemStore } from "#lib/stores/library-items.svelte.js";
    import type { SeasonSummary } from "#lib/gql/schema.js";
    import type { GqlSeasonFull } from "#lib/services/riven-media.js";

    interface Props {
        seasons: SeasonSummary[];
        selectedSeason?: string;
        stateBySeasonNumber: Map<number, GqlSeasonFull>;
        episodeCountBySeasonNumber?: Map<number, number>;
        onSelectSeason: (season: string | undefined) => void;
        /** Bulk selection shared with the episode list; ticking a season selects its episodes. */
        store?: ItemStore;
    }

    let {
        seasons,
        selectedSeason,
        stateBySeasonNumber,
        episodeCountBySeasonNumber,
        onSelectSeason,
        store
    }: Props = $props();

    const canSelect = $derived(
        !!store &&
            (["RESET_ITEMS", "RETRY_ITEMS", "PAUSE_ITEMS", "DELETE_ITEMS"] as const).some((c) =>
                can(page.data.permissions, c)
            )
    );

    /** Riven ids of a season's episodes — what the bulk actions act on. */
    const episodeIds = (season: GqlSeasonFull | undefined) =>
        (season?.episodes ?? []).map((e) => e.id).filter((id): id is number => id != null);

    function toggleSeasonEpisodes(ids: number[]) {
        if (!store) return;
        if (ids.every((id) => store.has(id))) store.removeMany(ids);
        else store.addMany(ids);
    }
</script>

<Carousel.Root opts={{ dragFree: true, slidesToScroll: "auto" }}>
    <Carousel.Content class="-ml-2 pl-2" viewportClass="py-2 -my-2 px-2 -mx-2">
        {#each seasons as season (season.id)}
            {const rivenSeason = $derived(stateBySeasonNumber.get(season.number ?? 0))}
            {const episodeCount = $derived(episodeCountBySeasonNumber?.get(season.number ?? 0))}
            {const completedCount = $derived(rivenSeason?.episodes?.filter((e) => e.state === "Completed").length ?? 0)}
            {const ids = $derived(episodeIds(rivenSeason))}
            {const pickedCount = $derived(ids.filter((id) => store?.has(id)).length)}
            <Carousel.Item class="basis-auto pl-3">
                <div class="relative">
                <button type="button"
                    onclick={() => onSelectSeason(season.number?.toString())}
                    class={cn(
                        "group relative block transition-all",
                        selectedSeason === season.number?.toString()
                            ? ""
                            : "opacity-65 hover:opacity-90"
                    )}>
                    <PortraitCard
                        title={season.number === 0 ? "Specials" : `Season ${season.number}`}
                        image={season.image}
                        isActive={selectedSeason === season.number?.toString()}
                        class="w-28 md:w-32 lg:w-36">
                        {#snippet topRight()}
                            {#if rivenSeason?.state}
                                <StatusBadge state={rivenSeason.state} size="default" />
                            {/if}
                        {/snippet}
                    </PortraitCard>
                    {#if episodeCount != null && episodeCount > 0}
                        <div class="mt-1.5 flex items-center gap-1.5 px-0.5">
                            <div class="bg-muted h-1 flex-1 overflow-hidden rounded-full">
                                <div
                                    class="bg-primary h-full rounded-full transition-all duration-500"
                                    style="width: {Math.min(
                                        100,
                                        (completedCount / episodeCount) * 100
                                    )}%">
                                </div>
                            </div>
                            <span class="text-muted-foreground font-mono text-[10px]"
                                >{completedCount}/{episodeCount}</span>
                        </div>
                    {/if}
                </button>
                {#if canSelect && ids.length > 0}
                    <Checkbox
                        class="absolute top-2 left-2 z-10 h-5 w-5 bg-black/50 backdrop-blur-sm"
                        aria-label="Select every episode in {season.number === 0
                            ? 'Specials'
                            : `season ${season.number}`}"
                        checked={pickedCount === ids.length}
                        indeterminate={pickedCount > 0 && pickedCount < ids.length}
                        onCheckedChange={() => toggleSeasonEpisodes(ids)} />
                {/if}
                </div>
            </Carousel.Item>
        {/each}
    </Carousel.Content>
</Carousel.Root>
