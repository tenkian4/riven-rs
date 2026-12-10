<script lang="ts">
    import { MediaListStore, type BaseListItem } from "#lib/services/lists-cache.svelte.js";
    import ListItem from "#lib/components/list-item.svelte";
    import PortraitCardSkeleton from "#lib/components/media/portrait-card-skeleton.svelte";
    import type { Attachment } from "svelte/attachments";
    import PageShell from "#lib/components/page-shell.svelte";
    import { gqlClient } from "#lib/graphql-client.js";

    const ANILIST_TRENDING_QUERY = `query TrendingAnilist($page: Int!, $perPage: Int) {
        trendingAnilist(page: $page, perPage: $perPage) {
            results { id title posterPath mediaType year }
        }
    }`;

    const anilistTrendingStore = new MediaListStore<BaseListItem>({
        key: "anilistTrending",
        loader: (page) =>
            gqlClient<{
                trendingAnilist: {
                    results: Array<{
                        id: number;
                        title: string;
                        posterPath: string | null;
                        mediaType: string;
                        year: string;
                    }>;
                };
            }>(ANILIST_TRENDING_QUERY, { page, perPage: 20 }).then(
                (data) => data.trendingAnilist.results
            )
    });

    const loadOnVisible: Attachment<HTMLDivElement> = (node) => {
        const observer = new IntersectionObserver(
            (entries) => {
                if (
                    entries[0].isIntersecting &&
                    anilistTrendingStore.hasMore &&
                    !anilistTrendingStore.loading
                ) {
                    anilistTrendingStore.loadMore();
                }
            },
            { threshold: 0.1 }
        );

        observer.observe(node);
        return () => observer.disconnect();
    };
</script>

<svelte:head>
    <title>Trending Anime - Riven</title>
</svelte:head>

<PageShell width="wide" class="bg-background relative flex min-h-screen flex-col overflow-x-hidden">
    <!-- Immersive Background -->
    <div class="pointer-events-none fixed inset-0 z-0">
        <div
            class="bg-primary/5 absolute top-[-20%] left-[-10%] h-[600px] w-[600px] rounded-full blur-[120px]">
        </div>
    </div>

    <div class="relative z-10 flex w-full flex-col gap-6 pt-12 md:pt-0">
        <div class="flex flex-col">
            <h1
                class="text-foreground text-3xl font-bold tracking-tight drop-shadow-md sm:text-4xl lg:text-5xl">
                Trending Anime
            </h1>
        </div>

        {#if Array.isArray(anilistTrendingStore.items) && anilistTrendingStore.items.length > 0}
            <div
                class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-7 2xl:grid-cols-9">
                {#each anilistTrendingStore.items as item (item.id)}
                    <div class="aspect-[2/3] w-full">
                        <ListItem data={item} indexer="anilist" type={item.mediaType} />
                    </div>
                {/each}
                {#if anilistTrendingStore.loading}
                    {#each { length: 6 }, i}
                        <div class="aspect-[2/3] w-full">
                            <PortraitCardSkeleton />
                        </div>
                    {/each}
                {/if}
            </div>
        {:else if anilistTrendingStore.loading}
            <div
                class="grid grid-cols-2 gap-4 sm:grid-cols-3 md:grid-cols-4 md:gap-6 lg:grid-cols-5 xl:grid-cols-7 2xl:grid-cols-9">
                {#each { length: 12 }, i}
                    <div class="aspect-[2/3] w-full">
                        <PortraitCardSkeleton />
                    </div>
                {/each}
            </div>
        {:else}
            <div class="flex flex-col items-center justify-center gap-2 py-16 text-center">
                <p class="text-muted-foreground text-lg">No trending anime found</p>
                <p class="text-muted-foreground text-sm">Try refreshing the page.</p>
            </div>
        {/if}
        <div {@attach loadOnVisible}></div>
    </div>
</PageShell>
