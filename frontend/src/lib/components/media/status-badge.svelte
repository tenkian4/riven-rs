<script lang="ts">
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { cn } from "#lib/utils.js";
    import { statusDotClass } from "#lib/utils/status-badge.js";

    type Size = "sm" | "default";

    let {
        state,
        size = "sm",
        expandOnHover = false,
        class: className
    }: { state: string; size?: Size; expandOnHover?: boolean; class?: string } = $props();

    const sizeClasses = $derived(
        size === "default" ? "h-auto px-3 py-1 text-xs" : "h-auto px-2.5 py-0.5 text-[11px]"
    );
</script>

{#if expandOnHover}
    <span
        role="status"
        aria-label="Status: {state}"
        title={state}
        class={cn(
            "group/status bg-background/75 hover:bg-background/90 hover:border-border/80 text-foreground inline-flex items-center rounded-full border border-transparent p-0.5 shadow-md backdrop-blur-md transition-all duration-300 ease-out hover:gap-1.5 hover:px-2.5 hover:py-0.5",
            className
        )}>
        <span
            class="grid grid-cols-[0fr] opacity-0 transition-all duration-300 ease-out group-hover/status:grid-cols-[1fr] group-hover/status:opacity-100">
            <span class="overflow-hidden text-[11px] font-medium whitespace-nowrap">
                {state}
            </span>
        </span>
        <span
            class={cn(
                "size-3.5 shrink-0 rounded-full transition-all duration-300 group-hover/status:size-2.5",
                statusDotClass(state)
            )}
            aria-hidden="true"></span>
    </span>
{:else}
    <Badge
        variant="outline"
        class={cn(
            "bg-background/80 border-border/70 text-foreground inline-flex items-center justify-center gap-1.5 font-medium shadow-sm backdrop-blur-md",
            sizeClasses,
            className
        )}>
        <span class={cn("size-1.5 shrink-0 rounded-full", statusDotClass(state))} aria-hidden="true"
        ></span>
        <span>{state}</span>
    </Badge>
{/if}
