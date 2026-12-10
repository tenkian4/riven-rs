<script lang="ts">
    import * as Chart from "#lib/components/ui/chart/index.js";
    import { PieChart } from "layerchart";
    import type { ProviderBreakdown } from "#lib/gql/schema.js";
    import { sourceColor, sourceLabel } from "./viz.js";

    let { data }: { data: ProviderBreakdown[] } = $props();

    const rows = $derived.by(() =>
        data
            .filter((item) => item.count > 0)
            .map((item) => ({
                label: sourceLabel(item.provider),
                value: item.count,
                color: sourceColor(item.provider)
            }))
    );
    const total = $derived(rows.reduce((sum, item) => sum + item.value, 0));
</script>

<section class="border-border/60 border-b py-8">
    <h2 class="text-base font-semibold">Download Sources</h2>

    {#if rows.length === 0}
        <p class="text-muted-foreground mt-6 text-sm">No completed downloads yet.</p>
    {:else}
        <div class="mt-6 grid items-center gap-6 sm:grid-cols-[14rem_minmax(0,1fr)]">
            <Chart.Container config={{}} class="mx-auto h-56 w-56">
                <PieChart
                    data={rows}
                    key="label"
                    value="value"
                    c="color"
                    innerRadius={-50}
                    cornerRadius={5}
                    padAngle={0.02}
                    padding={{ top: 16, bottom: 32, left: 32, right: 16 }}>
                    {#snippet tooltip()}
                        <Chart.Tooltip />
                    {/snippet}
                </PieChart>
            </Chart.Container>
            <div class="space-y-3">
                {#each rows as item (item.label)}
                    <div class="flex items-center gap-2">
                        <span
                            class="inline-block h-3 w-3 shrink-0 rounded-sm"
                            style="background-color: {item.color}"></span>
                        <span class="text-sm text-foreground/80">{item.label}</span>
                        <span class="ml-auto font-mono text-sm tabular-nums text-foreground">
                            {item.value.toLocaleString()}
                            <span class="text-muted-foreground">
                                ({Math.round((item.value / total) * 100)}%)
                            </span>
                        </span>
                    </div>
                {/each}
            </div>
        </div>
    {/if}
</section>
