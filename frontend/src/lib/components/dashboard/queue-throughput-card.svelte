<script lang="ts">
    import * as Chart from "#lib/components/ui/chart/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { AreaChart, BarChart } from "layerchart";
    import { curveMonotoneX } from "d3-shape";
    import type { QueueThroughput, ThroughputWindow } from "#lib/gql/schema.js";

    let {
        throughput,
        window: selectedWindow = $bindable()
    }: { throughput: QueueThroughput | null; window: ThroughputWindow } = $props();

    const WINDOWS: { value: ThroughputWindow; label: string }[] = [
        { value: "HOUR", label: "1h" },
        { value: "DAY", label: "24h" },
        { value: "WEEK", label: "7d" },
        { value: "FORTNIGHT", label: "14d" },
        { value: "MONTH", label: "30d" }
    ];

    let width = $state(0);
    let showTable = $state(false);

    const spansDays = $derived(selectedWindow !== "HOUR" && selectedWindow !== "DAY");

    // Pre-history buckets are not zero throughput, they are unrecorded. Mark
    // them out of the chart data rather than drawing a flat line.
    const since = $derived(throughput?.recordingSince ?? null);
    const rows = $derived(
        (throughput?.points ?? []).map((point, idx) => ({
            idx,
            at: point.at,
            completed: point.completed,
            failed: point.failed,
            recorded: since === null || point.at + (throughput?.bucketSeconds ?? 0) > since
        }))
    );
    const recordedRows = $derived(rows.filter((row) => row.recorded));

    function label(at: number) {
        const date = new Date(at * 1000);
        return spansDays
            ? date.toLocaleDateString(undefined, { day: "numeric", month: "short" })
            : date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
    }

    const ticks = $derived.by(() => {
        const step = Math.max(1, Math.ceil(rows.length / Math.max(3, Math.floor(width / 96))));
        return rows.filter((_, i) => i % step === 0).map((row) => row.idx);
    });
    const tickLabel = (idx: number) => (rows[idx] ? label(rows[idx].at) : "");

    const failureRate = $derived.by(() => {
        const total = (throughput?.completed ?? 0) + (throughput?.failed ?? 0);
        return total === 0 ? 0 : ((throughput?.failed ?? 0) / total) * 100;
    });

    const bucketLabel = $derived.by(() => {
        const seconds = throughput?.bucketSeconds ?? 0;
        if (seconds >= 3600) return `${seconds / 3600} ${seconds === 3600 ? "hour" : "hours"}`;
        return `${seconds / 60} minutes`;
    });

    const padding = { top: 12, bottom: 28, left: 36, right: 12 };
</script>

<section class="rounded-2xl border border-white/10 bg-white/5 p-5">
    <div class="flex flex-wrap items-start justify-between gap-3">
        <div>
            <h2 class="text-base font-semibold">Throughput</h2>
            <p class="text-muted-foreground text-sm">Jobs that completed or failed, across every queue</p>
        </div>
        <div class="flex gap-1.5">
            {#each WINDOWS as option (option.value)}
                <Button
                    size="sm"
                    variant={selectedWindow === option.value ? "default" : "outline"}
                    onclick={() => (selectedWindow = option.value)}>{option.label}</Button>
            {/each}
        </div>
    </div>

    <div class="mt-4 grid grid-cols-3 gap-3">
        <div class="rounded-xl bg-black/20 p-3">
            <div class="text-muted-foreground flex items-center gap-1.5 text-xs">
                <span class="size-2 rounded-full bg-emerald-500"></span>Completed
            </div>
            <div class="text-2xl font-semibold">{(throughput?.completed ?? 0).toLocaleString()}</div>
        </div>
        <div class="rounded-xl bg-black/20 p-3">
            <div class="text-muted-foreground flex items-center gap-1.5 text-xs">
                <span class="size-2 rounded-full bg-red-500"></span>Failed
            </div>
            <div class="text-2xl font-semibold">{(throughput?.failed ?? 0).toLocaleString()}</div>
        </div>
        <div class="rounded-xl bg-black/20 p-3">
            <div class="text-muted-foreground text-xs">Failure rate</div>
            <div class="text-2xl font-semibold">{failureRate.toFixed(1)}%</div>
        </div>
    </div>

    {#if showTable}
        <div class="mt-4 max-h-72 overflow-auto rounded-xl border border-white/10">
            <table class="w-full text-sm">
                <thead class="text-muted-foreground bg-black/20 text-left text-xs">
                    <tr>
                        <th class="px-3 py-2">Period starting</th>
                        <th class="px-3 py-2">Completed</th>
                        <th class="px-3 py-2">Failed</th>
                    </tr>
                </thead>
                <tbody>
                    {#each [...recordedRows].reverse() as row (row.at)}
                        <tr class="border-t border-white/5">
                            <td class="px-3 py-1.5">{new Date(row.at * 1000).toLocaleString()}</td>
                            <td class="px-3 py-1.5">{row.completed}</td>
                            <td class="px-3 py-1.5">{row.failed}</td>
                        </tr>
                    {/each}
                </tbody>
            </table>
        </div>
    {:else if recordedRows.length === 0}
        <p class="text-muted-foreground mt-6 text-sm">Nothing recorded for this period yet.</p>
    {:else}
        <div bind:clientWidth={width} class="mt-4 min-w-0">
            <p class="text-muted-foreground mb-1 text-xs">
                <span class="font-medium text-emerald-400">Completed</span> per {bucketLabel}
            </p>
            <Chart.Container config={{}} class="h-44 w-full">
                <AreaChart
                    data={recordedRows}
                    x="idx"
                    series={[{ key: "completed", label: "Completed", color: "#10b981" }]}
                    {padding}
                    props={{
                        area: { curve: curveMonotoneX, "fill-opacity": 0.15 },
                        spline: { curve: curveMonotoneX },
                        xAxis: { ticks, format: tickLabel }
                    }}>
                    {#snippet tooltip()}
                        <Chart.Tooltip />
                    {/snippet}
                </AreaChart>
            </Chart.Container>
            <p class="text-muted-foreground mt-3 mb-1 text-xs">
                <span class="font-medium text-red-400">Failed</span> per {bucketLabel} · jobs that ran
                out of attempts
            </p>
            <Chart.Container config={{}} class="h-24 w-full">
                <BarChart
                    data={recordedRows}
                    x="idx"
                    series={[{ key: "failed", label: "Failed", color: "#ef4444" }]}
                    {padding}
                    props={{ xAxis: { ticks, format: tickLabel } }}>
                    {#snippet tooltip()}
                        <Chart.Tooltip />
                    {/snippet}
                </BarChart>
            </Chart.Container>
        </div>
    {/if}

    <div class="mt-3 flex flex-wrap items-center justify-between gap-2">
        <Button size="sm" variant="outline" onclick={() => (showTable = !showTable)}>
            {showTable ? "Show chart" : "Show table"}
        </Button>
        {#if since}
            <span class="text-muted-foreground text-xs">
                Recording since {new Date(since * 1000).toLocaleString()}
            </span>
        {/if}
    </div>
</section>
