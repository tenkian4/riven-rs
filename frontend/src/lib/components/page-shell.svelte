<script lang="ts">
    import { cn } from "#lib/utils.js";
    import { fly } from "svelte/transition";
    import { cubicOut } from "svelte/easing";
    import type { HTMLAttributes } from "svelte/elements";

    type Width = "narrow" | "standard" | "wide" | "full";

    interface Props extends HTMLAttributes<HTMLDivElement> {
        width?: Width;
    }

    const WIDTH_CLASSES: Record<Width, string> = {
        narrow: "mx-auto w-full max-w-5xl",
        standard: "mx-auto w-full max-w-7xl",
        wide: "mx-auto w-full max-w-[2400px]",
        full: ""
    };

    let { width = "full", class: className, children, ...restProps }: Props = $props();
</script>

<div
    in:fly|global={{ y: 20, duration: 600, easing: cubicOut }}
    class={cn(
        "mt-4 flex flex-col gap-6 p-4 pb-24 md:mt-14 md:gap-8 md:p-8 md:px-16",
        WIDTH_CLASSES[width],
        className
    )}
    {...restProps}>
    {@render children?.()}
</div>
