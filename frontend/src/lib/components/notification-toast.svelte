<script lang="ts">
    import ArrowRight from "@lucide/svelte/icons/arrow-right";
    import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
    import OctagonXIcon from "@lucide/svelte/icons/octagon-x";
    import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";

    let {
        title,
        description,
        severity = "success",
        href = null,
        onSelect,
        closeToast
    }: {
        title: string;
        description?: string;
        severity?: "success" | "warning" | "error";
        href?: string | null;
        onSelect?: () => void;
        closeToast?: () => void;
    } = $props();

    function handleClick() {
        onSelect?.();
        closeToast?.();
    }
</script>

{#snippet toastBody()}
    <div class="shrink-0">
        {#if severity === "error"}
            <OctagonXIcon class="text-destructive size-4" />
        {:else if severity === "warning"}
            <TriangleAlertIcon class="size-4 text-amber-400" />
        {:else}
            <CircleCheckIcon class="text-primary size-4" />
        {/if}
    </div>
    <div class="min-w-0 flex-1">
        <p class="riven-toast-title truncate">{title}</p>
        {#if description}
            <p class="riven-toast-description mt-0.5 line-clamp-2">{description}</p>
        {/if}
    </div>
    {#if href}
        <ArrowRight
            class="text-muted-foreground group-hover:text-primary size-4 shrink-0 transition-transform duration-150 group-hover:translate-x-0.5" />
    {/if}
{/snippet}

{#if href}
    <a
        {href}
        onclick={handleClick}
        class="group flex w-full cursor-pointer items-center gap-3 text-left no-underline *:pointer-events-none">
        {@render toastBody()}
    </a>
{:else}
    <div class="flex w-full items-center gap-3 text-left">
        {@render toastBody()}
    </div>
{/if}
