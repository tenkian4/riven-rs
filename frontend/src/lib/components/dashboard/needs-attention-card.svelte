<script lang="ts">
    import { resolve } from "$app/paths";
    import CircleAlert from "@lucide/svelte/icons/circle-alert";
    import CircleCheck from "@lucide/svelte/icons/circle-check";
    import TriangleAlert from "@lucide/svelte/icons/triangle-alert";
    import Info from "@lucide/svelte/icons/info";
    import type { NeedsAttention, StuckItem } from "#lib/gql/schema.js";
    import { formatDuration } from "./viz";

    let { attention }: { attention: NeedsAttention | undefined } = $props();

    // Severity is never colour alone: each carries an icon and its word.
    const SEVERITY = {
        PROBLEM: { label: "Problem", icon: CircleAlert, tone: "text-red-400" },
        WARNING: { label: "Warning", icon: TriangleAlert, tone: "text-amber-400" },
        INFO: { label: "Waiting", icon: Info, tone: "text-sky-400" }
    } as const;

    function href(item: StuckItem): string | null {
        const mediaType = item.linkType === "movie" ? "movie" : "tv";
        const to = (id: string, query = "") =>
            resolve("/(protected)/details/media/[id]/[mediaType]", { id, mediaType }) + query;
        if (item.tmdbId) return to(item.tmdbId);
        if (item.tvdbId) return to(item.tvdbId, "?indexer=tvdb");
        return null;
    }
</script>

{#if attention}
    <section class="border-border/60 border-b py-8">
        {#if attention.total === 0}
            <h2 class="mb-5 text-base font-semibold">Needs Attention</h2>
            <div class="flex items-center gap-2 text-sm text-foreground/80">
                <CircleCheck class="size-4 text-emerald-400" aria-hidden="true" />
                <span>Nothing is stuck. Every wanted, released item has a file or is on its way.</span>
            </div>
        {:else}
            <div class="mb-5 flex flex-wrap items-baseline justify-between gap-3">
                <h2 class="text-base font-semibold">Needs Attention</h2>
                <span class="text-muted-foreground text-sm">
                    {attention.total.toLocaleString()} wanted item{attention.total === 1 ? "" : "s"}
                    with no file{attention.total > attention.items.length
                        ? `, the ${attention.items.length} waiting longest shown`
                        : ""}
                </span>
            </div>
            <ul class="divide-border/60 divide-y">
                {#each attention.items as item (item.mediaItemId)}
                    {@const sev = SEVERITY[item.severity]}
                    {@const link = href(item)}
                    <li class="flex items-start gap-3 py-3">
                        <sev.icon class="mt-0.5 size-4 shrink-0 {sev.tone}" aria-hidden="true" />
                        <div class="min-w-0 flex-1">
                            <div class="flex flex-wrap items-baseline gap-x-2">
                                {#if link}
                                    <a
                                        href={link}
                                        class="truncate text-sm font-medium hover:underline">
                                        {item.title}
                                    </a>
                                {:else}
                                    <span class="truncate text-sm font-medium">{item.title}</span>
                                {/if}
                                {#if item.episodeTag}
                                    <span class="text-muted-foreground font-mono text-xs">
                                        {item.episodeTag}
                                    </span>
                                {/if}
                            </div>
                            <p class="text-muted-foreground mt-0.5 text-sm">
                                <span class={sev.tone}>{sev.label}:</span>
                                {item.reason}
                            </p>
                        </div>
                        <span
                            class="text-muted-foreground shrink-0 text-xs tabular-nums"
                            title="Time since it was added or aired, whichever is later">
                            {formatDuration(item.waitingHours)}
                        </span>
                    </li>
                {/each}
            </ul>
        {/if}
    </section>
{/if}
