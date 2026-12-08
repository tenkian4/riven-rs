<script lang="ts">
    import * as Tooltip from "#lib/components/ui/tooltip/index.js";
    import type { Snippet } from "svelte";

    /**
     * Hover/focus tooltip around something that is already interactive (a button
     * or a dialog trigger). The trigger is a plain `<span>` so we never nest a
     * `<button>` inside the tooltip's own button.
     */
    let { label, children }: { label: string; children: Snippet } = $props();
</script>

<Tooltip.Provider>
    <Tooltip.Root>
        <Tooltip.Trigger>
            {#snippet child({ props })}
                <span {...props} class="inline-flex">{@render children()}</span>
            {/snippet}
        </Tooltip.Trigger>
        <Tooltip.Content class="max-w-64 text-center font-medium">{label}</Tooltip.Content>
    </Tooltip.Root>
</Tooltip.Provider>
