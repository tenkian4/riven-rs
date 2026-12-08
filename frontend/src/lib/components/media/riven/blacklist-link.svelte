<script lang="ts">
    import { page } from "$app/state";
    import { resolve } from "$app/paths";
    import { can } from "#lib/permissions.js";
    import { Button, type ButtonSize } from "#lib/components/ui/button/index.js";
    import Hint from "#lib/components/hint.svelte";
    import Ban from "@lucide/svelte/icons/ban";

    /**
     * Opens the Blacklist page filtered to one riven item and everything beneath
     * it (a show brings its seasons and episodes). Renders nothing for callers who
     * can't see the blacklist, or when the title has no riven item yet.
     */
    interface Props {
        /** The riven media item id (not a TMDB/TVDB id). */
        itemId: number | string | null | undefined;
        /** Shown in the page's "filtered to" chip; display only. */
        title: string | null | undefined;
        /** Button text; omit for an icon-only button. */
        label?: string;
        size?: ButtonSize;
        class?: string;
    }

    let { itemId, title, label, size = "sm", class: className = "" }: Props = $props();

    const href = $derived.by(() => {
        const params = new URLSearchParams({ item: String(itemId) });
        if (title) params.set("title", title);
        return `${resolve("/(protected)/blacklist")}?${params}`;
    });
</script>

{#if itemId != null && can(page.data.permissions, "DELETE_ITEMS")}
    <Hint label="Show the releases blacklisted for {title ?? 'this item'}, and why">
        <Button
            {href}
            {size}
            variant="secondary"
            aria-label="Blacklisted releases for {title ?? 'this item'}"
            class="border-border text-muted-foreground hover:bg-muted hover:text-foreground border bg-transparent {label
                ? 'px-4'
                : 'px-2'} {className}">
            <Ban class="h-3.5 w-3.5 {label ? 'mr-1.5' : ''}" />
            {label ?? ""}
        </Button>
    </Hint>
{/if}
