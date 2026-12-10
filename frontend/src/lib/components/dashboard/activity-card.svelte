<script lang="ts">
    import Heatmap from "#lib/components/heatmap.svelte";

    let { activity }: { activity: Record<string, number> } = $props();

    const heatmapColors = [
        "var(--muted)",
        "color-mix(in oklab, var(--primary) 28%, var(--muted))",
        "color-mix(in oklab, var(--primary) 52%, var(--muted))",
        "color-mix(in oklab, var(--primary) 76%, var(--muted))",
        "var(--primary)"
    ];

    const heatmapLegend = [
        { label: "None", color: heatmapColors[0] },
        { label: "Low", color: heatmapColors[1] },
        { label: "Med", color: heatmapColors[2] },
        { label: "High", color: heatmapColors[3] },
        { label: "Peak", color: heatmapColors[4] }
    ];

    const year = new Date().getFullYear();
    const total = $derived(
        Object.entries(activity)
            .filter(([date]) => date.startsWith(`${year}-`))
            .reduce((sum, [, count]) => sum + count, 0)
    );
</script>

<section class="border-border/60 border-b py-8">
    <div class="mb-5 flex flex-wrap items-baseline justify-between gap-3">
        <h2 class="text-base font-semibold">Activity Chart</h2>
        <span class="text-muted-foreground text-sm tabular-nums">
            {total.toLocaleString()} item{total === 1 ? "" : "s"} in {year}
        </span>
    </div>

    <div class="-mt-16 min-w-0 overflow-x-auto pt-16">
        <Heatmap data={activity} {year} colors={heatmapColors} />
    </div>

    <div class="mt-4 flex flex-wrap items-center justify-end gap-4">
        {#each heatmapLegend as item (item.label)}
            <div class="flex items-center gap-1.5">
                <span
                    class="border-border/40 inline-block h-3 w-3 shrink-0 rounded-sm border"
                    style="background-color: {item.color}"></span>
                <span class="text-muted-foreground text-xs">{item.label}</span>
            </div>
        {/each}
    </div>
</section>
