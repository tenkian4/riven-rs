<script lang="ts">
    import type { StorageInsights } from "#lib/gql/schema.js";
    import { formatSize } from "./viz";

    let { storage }: { storage: StorageInsights | undefined } = $props();

    // Growth: library size at the end of each week, as one area with a line on top.
    const W = 640;
    const H = 150;
    const PAD = { top: 8, bottom: 4 };
    const growth = $derived(storage?.growth ?? []);
    const maxBytes = $derived(Math.max(1, ...growth.map((g) => g.cumulativeBytes)));
    const points = $derived(
        growth.map((g, i) => ({
            x: growth.length <= 1 ? W / 2 : (i / (growth.length - 1)) * W,
            y: PAD.top + (1 - g.cumulativeBytes / maxBytes) * (H - PAD.top - PAD.bottom),
            ...g
        }))
    );
    const line = $derived(points.map((p, i) => `${i ? "L" : "M"}${p.x},${p.y}`).join(" "));
    const area = $derived(
        points.length ? `${line} L${W},${H} L0,${H} Z` : ""
    );
    let hovered = $state<number | null>(null);
    const active = $derived(hovered === null ? null : points[hovered]);

    const weekLabel = (week: string) =>
        new Date(`${week}T12:00:00`).toLocaleDateString(undefined, {
            month: "short",
            day: "numeric",
            year: "2-digit"
        });

    const biggestMax = $derived(Math.max(1, ...(storage?.biggestTitles ?? []).map((t) => t.bytes)));
    const resolutionMax = $derived(
        Math.max(1, ...(storage?.byResolution ?? []).map((t) => t.bytes))
    );

</script>

{#if storage && storage.totalFiles > 0}
    <section class="border-border/60 border-b py-8">
        <div class="mb-5 flex flex-wrap items-baseline justify-between gap-x-6 gap-y-1">
            <h2 class="text-base font-semibold">Storage</h2>
            <span class="text-muted-foreground text-sm">
                {storage.totalFiles.toLocaleString()} files
            </span>
        </div>

        <div class="grid gap-x-12 gap-y-8 lg:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
            <div class="min-w-0">
                <p class="text-5xl font-semibold tracking-tight tabular-nums text-foreground">
                    {formatSize(storage.totalBytes)}
                </p>
                <p class="text-muted-foreground mt-1 text-sm">in the library</p>

                {#if points.length > 1}
                    <div class="relative mt-6">
                        <svg
                            viewBox="0 0 {W} {H}"
                            preserveAspectRatio="none"
                            class="h-40 w-full overflow-visible"
                            role="img"
                            aria-label="Library size by week, growing to {formatSize(
                                storage.totalBytes
                            )}">
                            <path d={area} fill="var(--viz-1)" opacity="0.14" />
                            <path
                                d={line}
                                fill="none"
                                stroke="var(--viz-1)"
                                stroke-width="2"
                                stroke-linejoin="round"
                                vector-effect="non-scaling-stroke" />
                            {#if active}
                                <line
                                    x1={active.x}
                                    x2={active.x}
                                    y1="0"
                                    y2={H}
                                    stroke="currentColor"
                                    opacity="0.3"
                                    vector-effect="non-scaling-stroke" />
                            {/if}
                            {#each points as p, i (p.week)}
                                <!-- Wide invisible strips so the pointer only has to be near a week. -->
                                <!-- svelte-ignore a11y_no_static_element_interactions -->
                                <rect
                                    x={p.x - W / points.length / 2}
                                    y="0"
                                    width={W / points.length}
                                    height={H}
                                    fill="transparent"
                                    onpointerenter={() => (hovered = i)}
                                    onpointerleave={() => (hovered = null)} />
                            {/each}
                        </svg>
                        {#if active}
                            <div
                                class="bg-popover text-popover-foreground border-border pointer-events-none absolute top-0 z-10 w-44 rounded-md border px-3 py-2 text-xs shadow-md"
                                style="left: clamp(0px, calc({active.x / W} * 100% - 5.5rem), calc(100% - 11rem))">
                                <div class="text-muted-foreground">Week of {weekLabel(String(active.week))}</div>
                                <div class="text-sm font-semibold">{formatSize(active.cumulativeBytes)}</div>
                                <div class="text-muted-foreground">
                                    +{formatSize(active.addedBytes)} that week
                                </div>
                            </div>
                        {/if}
                        <div class="text-muted-foreground mt-1 flex justify-between text-xs">
                            <span>{weekLabel(String(points[0].week))}</span>
                            <span>{weekLabel(String(points[points.length - 1].week))}</span>
                        </div>
                    </div>
                {/if}
            </div>

            <div class="min-w-0 space-y-8">
                <div>
                    <h3 class="mb-3 text-sm font-medium text-foreground/80">By resolution</h3>
                    <ul class="space-y-3">
                        {#each storage.byResolution as row (row.label)}
                            <li>
                                <div class="mb-1 flex items-baseline justify-between gap-3 text-sm">
                                    <span class="text-foreground/80">{row.label}</span>
                                    <span class="font-mono text-foreground">
                                        {formatSize(row.bytes)}
                                        <span class="text-muted-foreground">
                                            · {row.files.toLocaleString()} files
                                        </span>
                                    </span>
                                </div>
                                <div class="bg-muted h-2 overflow-hidden rounded-full">
                                    <div
                                        class="h-full rounded-full"
                                        style="width: {(row.bytes / resolutionMax) *
                                            100}%; background: var(--viz-1)">
                                    </div>
                                </div>
                            </li>
                        {/each}
                    </ul>
                </div>

                {#if storage.byProfile.length > 1}
                    <div>
                        <h3 class="mb-3 text-sm font-medium text-foreground/80">By profile</h3>
                        <ul class="space-y-1 text-sm">
                            {#each storage.byProfile as row (row.label)}
                                <li class="flex justify-between gap-3">
                                    <span class="text-foreground/80">{row.label}</span>
                                    <span class="font-mono text-foreground">{formatSize(row.bytes)}</span>
                                </li>
                            {/each}
                        </ul>
                    </div>
                {/if}
            </div>
        </div>

        <div class="mt-8">
            <h3 class="mb-3 text-sm font-medium text-foreground/80">Biggest titles</h3>
            <ul class="grid gap-x-12 gap-y-3 md:grid-cols-2">
                {#each storage.biggestTitles as title, index (title.mediaItemId)}
                    <li>
                        <div class="mb-1 flex items-baseline justify-between gap-3 text-sm">
                            <span class="min-w-0 truncate text-foreground/80">
                                <span class="text-muted-foreground mr-1 tabular-nums">{index + 1}.</span>
                                {title.title}
                            </span>
                            <span class="shrink-0 font-mono text-foreground">
                                {formatSize(title.bytes)}
                                {#if title.files > 1}
                                    <span class="text-muted-foreground">· {title.files}</span>
                                {/if}
                            </span>
                        </div>
                        <div class="bg-muted h-2 overflow-hidden rounded-full">
                            <div
                                class="h-full rounded-full"
                                style="width: {(title.bytes / biggestMax) *
                                    100}%; background: var(--viz-1)">
                            </div>
                        </div>
                    </li>
                {/each}
            </ul>
        </div>
    </section>
{/if}
