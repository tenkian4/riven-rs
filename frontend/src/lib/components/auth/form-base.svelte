<script lang="ts">
    import type { Component, Snippet } from "svelte";
    import * as Card from "#lib/components/ui/card/index.js";
    import { cn } from "#lib/utils.js";

    interface Props {
        title: string;
        description?: string;
        icon?: Component<{ class?: string }>;
        class?: string;
        content: Snippet;
        footer?: Snippet;
    }

    let {
        title,
        description = undefined,
        icon: Icon = undefined,
        class: className = "",
        content,
        footer
    }: Props = $props();
</script>

<Card.Root class={cn("border-border/80 bg-card/80 flex flex-col gap-5 py-5", className)}>
    <Card.Header class="px-5">
        <div class="flex items-start gap-3">
            {#if Icon}
                <div
                    class="bg-primary/10 text-primary flex size-9 shrink-0 items-center justify-center rounded-lg">
                    <Icon class="size-4" />
                </div>
            {/if}
            <div class="min-w-0">
                <Card.Title class="text-base font-semibold">{title}</Card.Title>
                {#if description}
                    <Card.Description class="mt-0.5 text-sm">{description}</Card.Description>
                {/if}
            </div>
        </div>
    </Card.Header>

    <Card.Content class="px-5">
        {@render content?.()}
    </Card.Content>

    {#if footer}
        <Card.Footer class="border-border/60 flex justify-end border-t px-5 pt-4">
            {@render footer?.()}
        </Card.Footer>
    {/if}
</Card.Root>
