<script lang="ts">
    import * as Tooltip from "#lib/components/ui/tooltip/index.js";
    import type { Snippet } from "svelte";

    let {
        trigger,
        content,
        class: className = "",
        side = "top",
        sideOffset = 6,
        ...restProps
    }: {
        trigger: Snippet;
        content: Snippet;
        class?: string;
        side?: "top" | "right" | "bottom" | "left";
        sideOffset?: number;
    } = $props();
</script>

<Tooltip.Provider>
    <Tooltip.Root>
        <Tooltip.Trigger {...restProps}>
            {#snippet child({ props })}
                <span class={className} {...props}>
                    {@render trigger()}
                </span>
            {/snippet}
        </Tooltip.Trigger>
        <Tooltip.Content {side} {sideOffset} class="font-medium">
            {@render content()}
        </Tooltip.Content>
    </Tooltip.Root>
</Tooltip.Provider>
