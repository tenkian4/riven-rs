<script lang="ts">
    import type { QualityInsights } from "#lib/gql/schema.js";

    let { quality }: { quality: QualityInsights | undefined } = $props();

    // One whole split into a few parts: a tall segmented bar with a legend.
    // Resolutions keep a fixed hue by name so a filter never repaints them.
    const RES_COLORS: Record<string, string> = {
        "2160p": "var(--viz-1)",
        "1080p": "var(--viz-2)",
        "720p": "var(--viz-3)"
    };
    const resColor = (label: string) => RES_COLORS[label] ?? "var(--viz-other)";

    const resolutions = $derived(quality?.resolutions ?? []);
    const resTotal = $derived(resolutions.reduce((n, r) => n + r.files, 0));
    // Share by files: the count of titles at each quality, not the space they take
    // (that is on the storage card).
    const resRows = $derived([...resolutions].sort((a, b) => b.files - a.files));
    const sources = $derived((quality?.sources ?? []).slice(0, 7));
    const sourceMax = $derived(Math.max(1, ...sources.map((s) => s.files)));
    const hdr = $derived(quality?.hdr ?? []);
    const hdrTotal = $derived(hdr.reduce((n, h) => n + h.files, 0));
    const pct = (n: number, total: number) => (total ? Math.round((n / total) * 100) : 0);
</script>

{#if quality && resTotal > 0}
    <section class="border-border/60 border-b py-8">
        <h2 class="mb-5 text-base font-semibold">Quality Mix</h2>

        <div class="grid gap-x-12 gap-y-8 lg:grid-cols-2">
            <div class="min-w-0">
                <h3 class="mb-3 text-sm font-medium text-foreground/80">Resolution</h3>
                <div class="flex h-10 gap-[2px]" role="img"
                    aria-label="Files by resolution: {resRows
                        .map((r) => `${r.label} ${pct(r.files, resTotal)}%`)
                        .join(', ')}">
                    {#each resRows as r (r.label)}
                        <div
                            class="first:rounded-l-md last:rounded-r-md"
                            style="flex: {r.files} 1 0; background: {resColor(r.label)}; min-width: 2px"
                            title="{r.label}: {r.files.toLocaleString()} files ({pct(r.files, resTotal)}%)">
                        </div>
                    {/each}
                </div>
                <ul class="mt-4 space-y-1.5 text-sm">
                    {#each resRows as r (r.label)}
                        <li class="flex items-center gap-2">
                            <span class="inline-block size-3 rounded-sm" style="background: {resColor(r.label)}"
                            ></span>
                            <span class="text-foreground/80">{r.label}</span>
                            <span class="ml-auto font-mono text-foreground">
                                {r.files.toLocaleString()}
                                <span class="text-muted-foreground">· {pct(r.files, resTotal)}%</span>
                            </span>
                        </li>
                    {/each}
                </ul>

                {#if quality.belowCutoff.length > 0}
                    <div class="mt-6 space-y-3">
                        <h3 class="text-sm font-medium text-foreground/80">Below the upgrade cutoff</h3>
                        {#each quality.belowCutoff as b (b.profile)}
                            <div>
                                <div class="mb-1 flex items-baseline justify-between gap-3 text-sm">
                                    <span class="text-foreground/80">
                                        {b.profile} <span class="text-muted-foreground">→ {b.cutoff}</span>
                                    </span>
                                    <span class="font-mono text-foreground">
                                        {b.below.toLocaleString()}
                                        <span class="text-muted-foreground">
                                            of {b.files.toLocaleString()} files
                                        </span>
                                    </span>
                                </div>
                                <div class="bg-muted h-2 overflow-hidden rounded-full">
                                    <div
                                        class="h-full rounded-full"
                                        style="width: {pct(b.below, b.files)}%; background: var(--viz-4)">
                                    </div>
                                </div>
                            </div>
                        {/each}
                        <p class="text-muted-foreground text-xs">
                            Only releases from the last 30 days are searched for upgrades.
                        </p>
                    </div>
                {/if}
            </div>

            <div class="min-w-0 space-y-8">
                <div>
                    <h3 class="mb-3 text-sm font-medium text-foreground/80">Source</h3>
                    <ul class="space-y-3">
                        {#each sources as s (s.label)}
                            <li>
                                <div class="mb-1 flex items-baseline justify-between gap-3 text-sm">
                                    <span class="text-foreground/80">{s.label}</span>
                                    <span class="font-mono text-foreground">{s.files.toLocaleString()}</span>
                                </div>
                                <div class="bg-muted h-2 overflow-hidden rounded-full">
                                    <div
                                        class="h-full rounded-full"
                                        style="width: {(s.files / sourceMax) * 100}%; background: var(--viz-1)">
                                    </div>
                                </div>
                            </li>
                        {/each}
                    </ul>
                </div>

                <div>
                    <h3 class="mb-3 text-sm font-medium text-foreground/80">Dynamic range</h3>
                    <ul class="space-y-1.5 text-sm">
                        {#each hdr as h (h.label)}
                            <li class="flex justify-between gap-3">
                                <span class="text-foreground/80">{h.label}</span>
                                <span class="font-mono text-foreground">
                                    {h.files.toLocaleString()}
                                    <span class="text-muted-foreground">· {pct(h.files, hdrTotal)}%</span>
                                </span>
                            </li>
                        {/each}
                    </ul>
                </div>
            </div>
        </div>
    </section>
{/if}
