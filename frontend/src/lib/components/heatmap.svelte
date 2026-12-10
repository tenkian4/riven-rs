<script lang="ts">
    /*
    Adapted from: svelte5-heatmap
    Source: https://github.com/FelipeIzolan/svelte5-heatmap
    License: MIT
    Author: Felipe Izolan
    */

    import { getColor } from "#lib/helpers.js";
    import { getCalendar } from "#lib/utils/date.js";
    import { cn } from "#lib/utils.js";

    type Props = {
        data: { [key: string]: number };
        year?: number;
        lday?: boolean;
        lmonth?: boolean;
        colors?: string[];
        class?: string;
    };

    const DAY_LABELS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"] as const;
    const MONTH_LABELS = [
        "Jan",
        "Feb",
        "Mar",
        "Apr",
        "May",
        "Jun",
        "Jul",
        "Aug",
        "Sep",
        "Oct",
        "Nov",
        "Dec"
    ] as const;

    let {
        data,
        colors = [
            "var(--muted)",
            "color-mix(in oklab, var(--primary) 28%, var(--muted))",
            "color-mix(in oklab, var(--primary) 52%, var(--muted))",
            "color-mix(in oklab, var(--primary) 76%, var(--muted))",
            "var(--primary)"
        ],
        class: className = "",
        year = new Date().getFullYear(),
        lday = true,
        lmonth = true
    }: Props = $props();

    let { max, calendar } = $derived(getCalendar(data, year));
    const weekCount = $derived(Math.max(...calendar.map((w) => w.length), 53));

    // Place each month label above the first week column containing a day of that month.
    const monthPositions = $derived.by(() => {
        const seen = new Set<number>();
        const positions: { month: number; col: number }[] = [];
        for (let col = 0; col < weekCount; col++) {
            for (let row = 0; row < calendar.length; row++) {
                const cell = calendar[row]?.[col];
                if (!cell) continue;
                const month = Number(cell.date.slice(5, 7)) - 1;
                if (month >= 0 && month < 12 && !seen.has(month)) {
                    seen.add(month);
                    positions.push({ month, col });
                }
            }
        }
        return positions;
    });

    let hovered = $state<{ date: string; value: number; col: number; row: number } | null>(null);

    const formatDateLabel = (isoDate: string) =>
        new Date(`${isoDate}T12:00:00`).toLocaleDateString(undefined, {
            weekday: "short",
            month: "short",
            day: "numeric",
            year: "numeric"
        });
</script>

<figure
    class={cn("relative m-0 w-full min-w-[680px] select-none", className)}
    aria-label="Activity heatmap for {year}"
    onmouseleave={() => (hovered = null)}>
    {#if hovered}
        <div
            class="bg-popover text-popover-foreground border-border pointer-events-none absolute -top-2 z-20 -translate-y-full rounded-md border px-3 py-2 text-xs shadow-md"
            style="left: clamp(0px, calc({((hovered.col + 0.5) / weekCount) * 100}% - 5.5rem), calc(100% - 11rem)); width: 11rem">
            <div class="text-muted-foreground">{formatDateLabel(hovered.date)}</div>
            <div class="mt-0.5 text-sm font-semibold tabular-nums">
                {#if hovered.value === 0}
                    No items
                {:else}
                    {hovered.value.toLocaleString()} item{hovered.value === 1 ? "" : "s"}
                {/if}
            </div>
        </div>
    {/if}

    <div class="grid items-center gap-x-2" style="grid-template-columns: {lday ? '2rem ' : ''}minmax(0, 1fr)">
        {#if lmonth}
            {#if lday}
                <div></div>
            {/if}
            <div
                class="text-muted-foreground relative mb-1.5 h-4 text-xs"
                style="display: grid; grid-template-columns: repeat({weekCount}, minmax(0, 1fr)); gap: 3px">
                {#each monthPositions as pos (pos.month)}
                    <span
                        class="overflow-visible whitespace-nowrap"
                        style="grid-column: {pos.col + 1} / span 4">
                        {MONTH_LABELS[pos.month]}
                    </span>
                {/each}
            </div>
        {/if}

        {#if lday}
            <div class="text-muted-foreground grid grid-rows-7 gap-[3px] text-[11px] leading-none">
                {#each DAY_LABELS as label, idx (label)}
                    <div class="flex items-center">
                        {idx % 2 === 0 ? label : ""}
                    </div>
                {/each}
            </div>
        {/if}

        <div class="grid grid-rows-7 gap-[3px]">
            {#each calendar as w, i (w.find(Boolean)?.date ?? i)}
                <div
                    class="grid gap-[3px]"
                    style="grid-template-columns: repeat({weekCount}, minmax(0, 1fr))">
                    {#each w as d, j (d ? d.date : `${i}-${j}`)}
                        {#if d}
                            <button
                                type="button"
                                aria-label="{formatDateLabel(d.date)}: {d.value} item{d.value === 1 ? '' : 's'}"
                                class="border-border/40 hover:ring-foreground/70 focus-visible:ring-ring aspect-square w-full rounded-[3px] border transition-shadow outline-none hover:ring-1 focus-visible:ring-2"
                                style="background-color: {getColor(colors, max, d.value)}"
                                data-date={d.date}
                                data-value={d.value}
                                onmouseenter={() =>
                                    (hovered = { date: d.date, value: d.value, col: j, row: i })}
                                onfocus={() =>
                                    (hovered = { date: d.date, value: d.value, col: j, row: i })}
                                onblur={() => (hovered = null)}
                                onclick={() =>
                                    (hovered = { date: d.date, value: d.value, col: j, row: i })}>
                            </button>
                        {:else}
                            <div class="aspect-square w-full"></div>
                        {/if}
                    {/each}
                </div>
            {/each}
        </div>
    </div>
</figure>
