<script lang="ts">
    import { Skeleton } from "#lib/components/ui/skeleton/index.js";
    import { cn } from "#lib/utils.js";

    interface Props {
        class?: string;
    }

    let { class: className }: Props = $props();
</script>

<div
    class={cn("bg-card relative aspect-[2/3] overflow-hidden rounded-lg shadow-md", className)}>
    <!-- Inner Border Overlay (matches PortraitCard) -->
    <div class="border-border pointer-events-none absolute inset-0 z-10 rounded-[inherit] border">
    </div>

    <!-- Skeleton background -->
    <Skeleton class="absolute inset-0 h-full w-full rounded-none" />

    <!-- Content overlay skeleton (matches PortraitCard layout) -->
    <div class="absolute inset-0 flex flex-col justify-end">
        <div
            class="bg-background/90 absolute inset-0"
            style="mask-image: linear-gradient(to bottom, transparent 40%, black 90%);">
        </div>
        <div class="relative z-10 flex flex-col items-center gap-1.5 p-3">
            <Skeleton class="h-4 w-4/5 rounded" />
            <Skeleton class="h-3 w-1/2 rounded" />
        </div>
    </div>
</div>
