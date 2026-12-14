<script lang="ts">
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { cn } from "#lib/utils.js";
    import { statusDotClass } from "#lib/utils/status-badge.js";

    type Size = "sm" | "default";

    let {
        state,
        size = "sm",
        class: className
    }: { state: string; size?: Size; class?: string } = $props();

    const sizeClasses = $derived(
        size === "default" ? "h-auto px-3 py-1 text-xs" : "h-auto px-2.5 py-0.5 text-[11px]"
    );
</script>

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
