<script lang="ts">
    import * as Tooltip from "#lib/components/ui/tooltip/index.js";
    import type { Snippet } from "svelte";

    let {
        trigger,
        content,
        class: className = "",
        ...restProps
    }: {
        trigger: Snippet;
        content: Snippet;
        class?: string;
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
        <Tooltip.Content class="font-medium">
            {@render content()}
        </Tooltip.Content>
    </Tooltip.Root>
</Tooltip.Provider>
