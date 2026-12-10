<script lang="ts">
    import type { TimeToAvailable } from "#lib/gql/schema.js";
    import { formatDuration } from "./viz";

    let { tta }: { tta: TimeToAvailable | undefined } = $props();
</script>

{#if tta}
    <section class="border-border/60 border-b py-8">
        <div class="mb-5 flex flex-wrap items-baseline justify-between gap-3">
            <h2 class="text-base font-semibold">Time to Available</h2>
            <span class="text-muted-foreground text-sm">
                from being wanted to the first file, for items added in the last 30 days
            </span>
        </div>

        {#if tta.items === 0}
            <p class="text-muted-foreground text-sm">
                No item added in the last 30 days has a file yet.
            </p>
        {:else}
            <div class="grid grid-cols-1 gap-x-10 gap-y-6 sm:grid-cols-3">
                <div>
                    <p class="text-4xl font-semibold tracking-tight tabular-nums text-foreground">
                        {formatDuration(tta.medianHours)}
                    </p>
                    <p class="mt-1 text-sm text-foreground/80">Typical (median)</p>
                    <p class="text-muted-foreground text-xs">half of items arrive faster than this</p>
                </div>
                <div>
                    <p class="text-4xl font-semibold tracking-tight tabular-nums text-foreground">
                        {formatDuration(tta.p90Hours)}
                    </p>
                    <p class="mt-1 text-sm text-foreground/80">Slow end (90th percentile)</p>
                    <p class="text-muted-foreground text-xs">
                        nine in ten arrive within this; the rest are usually waiting for a release
                    </p>
                </div>
                <div>
                    <p class="text-4xl font-semibold tracking-tight tabular-nums text-foreground">
                        {tta.items.toLocaleString()}
                    </p>
                    <p class="mt-1 text-sm text-foreground/80">Items measured</p>
                    <p class="text-muted-foreground text-xs">added in the last 30 days that have a file</p>
                </div>
            </div>
        {/if}
    </section>
{/if}
