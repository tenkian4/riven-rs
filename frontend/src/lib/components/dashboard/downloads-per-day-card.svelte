<script lang="ts">
    import type { DailyDownload } from "#lib/gql/schema.js";
    import { sourceColor, sourceLabel } from "./viz";

    let { downloads }: { downloads: DailyDownload[] } = $props();

    // Every day in the window, so a quiet day shows as a gap, not as a shorter axis.
    const DAYS = 30;

    const days = $derived.by(() => {
        const byDay = new Map<string, Map<string, number>>();
        for (const row of downloads) {
            const day = String(row.day);
            const sources = byDay.get(day) ?? new Map<string, number>();
            sources.set(row.source, (sources.get(row.source) ?? 0) + row.files);
            byDay.set(day, sources);
        }
        const out: { day: string; total: number; parts: [string, number][] }[] = [];
        const today = new Date();
        for (let i = DAYS - 1; i >= 0; i--) {
            const d = new Date(today);
            d.setDate(today.getDate() - i);
            const key = [
                d.getFullYear(),
                String(d.getMonth() + 1).padStart(2, "0"),
                String(d.getDate()).padStart(2, "0")
            ].join("-");
            const parts = [...(byDay.get(key) ?? new Map<string, number>())].sort((a, b) =>
                a[0].localeCompare(b[0])
            );
            out.push({ day: key, total: parts.reduce((n, [, c]) => n + c, 0), parts });
        }
        return out;
    });

    const peak = $derived(Math.max(1, ...days.map((d) => d.total)));
    const sources = $derived(
        [...new Set(downloads.map((d) => d.source))]
            .map((source) => ({
                source,
                files: downloads.filter((d) => d.source === source).reduce((n, d) => n + d.files, 0)
            }))
            .sort((a, b) => b.files - a.files)
    );
    const total = $derived(sources.reduce((n, s) => n + s.files, 0));
    let hovered = $state<number | null>(null);
    const active = $derived(hovered === null ? null : days[hovered]);

    const dayLabel = (day: string) =>
        new Date(`${day}T12:00:00`).toLocaleDateString(undefined, {
            month: "short",
            day: "numeric"
        });
</script>

<section class="border-border/60 border-b py-8">
    <div class="mb-5 flex flex-wrap items-baseline justify-between gap-3">
        <h2 class="text-base font-semibold">Downloads Per Day</h2>
        <span class="text-muted-foreground text-sm">
            {total.toLocaleString()} files in the last {DAYS} days
        </span>
    </div>

    {#if total === 0}
        <p class="text-muted-foreground text-sm">Nothing downloaded in the last {DAYS} days.</p>
    {:else}
        <div class="relative">
            <div class="flex h-44 items-end gap-[3px]">
                {#each days as day, index (day.day)}
                    <button
                        type="button"
                        class="flex h-full min-w-0 flex-1 cursor-default flex-col-reverse gap-[2px] outline-none"
                        onpointerenter={() => (hovered = index)}
                        onpointerleave={() => (hovered = null)}
                        onfocus={() => (hovered = index)}
                        onblur={() => (hovered = null)}
                        aria-label="{dayLabel(day.day)}: {day.total} files">
                        {#each day.parts as [source, files] (source)}
                            <div
                                class="w-full rounded-t-[3px] transition-opacity"
                                style="height: {(files / peak) * 100}%; background: {sourceColor(
                                    source
                                )}; opacity: {hovered === null || hovered === index ? 1 : 0.55}">
                            </div>
                        {/each}
                    </button>
                {/each}
            </div>
            <div class="text-muted-foreground mt-2 flex justify-between text-xs">
                <span>{dayLabel(days[0].day)}</span>
                <span>{dayLabel(days[days.length - 1].day)}</span>
            </div>

            {#if active}
                <div
                    class="bg-popover text-popover-foreground border-border pointer-events-none absolute top-0 z-10 rounded-md border px-3 py-2 text-xs shadow-md"
                    style="left: clamp(0px, calc({((hovered ?? 0) + 0.5) / DAYS} * 100% - 5rem), calc(100% - 10rem)); width: 10rem">
                    <div class="text-muted-foreground mb-1">{dayLabel(active.day)}</div>
                    <div class="mb-1 text-sm font-semibold">{active.total} files</div>
                    {#each active.parts as [source, files] (source)}
                        <div class="flex items-center gap-2">
                            <span class="inline-block h-0.5 w-3" style="background: {sourceColor(source)}"
                            ></span>
                            <span>{sourceLabel(source)}</span>
                            <span class="ml-auto tabular-nums">{files}</span>
                        </div>
                    {/each}
                </div>
            {/if}
        </div>

        <ul class="mt-4 flex flex-wrap gap-x-6 gap-y-2 text-sm">
            {#each sources as s (s.source)}
                <li class="flex items-center gap-2">
                    <span class="inline-block size-3 rounded-sm" style="background: {sourceColor(s.source)}"
                    ></span>
                    <span class="text-foreground/80">{sourceLabel(s.source)}</span>
                    <span class="font-mono tabular-nums text-foreground">{s.files.toLocaleString()}</span>
                </li>
            {/each}
        </ul>
    {/if}
</section>
