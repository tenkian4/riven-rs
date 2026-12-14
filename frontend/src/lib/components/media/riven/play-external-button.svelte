<script lang="ts">
    import { Button, type ButtonSize } from "#lib/components/ui/button/index.js";
    import { createScopedLogger } from "#lib/logger.js";
    import {
        ensureMediaServerProviders,
        fetchMediaServerDeepLink,
        getMediaServerProviders
    } from "#lib/services/media-server.svelte.js";
    import {
        formatMediaServerPlayLabel,
        isSafeHttpUrl
    } from "#lib/utils/media-server-play.js";
    import ExternalLink from "@lucide/svelte/icons/external-link";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import Play from "@lucide/svelte/icons/play";
    import { toast } from "svelte-sonner";

    interface Props {
        mediaItemId: number;
        size?: ButtonSize;
        class?: string;
        showPlayIcon?: boolean;
    }

    let {
        mediaItemId,
        size = "default",
        class: className = "px-4",
        showPlayIcon = true
    }: Props = $props();

    const logger = createScopedLogger("media-server-play");

    let loading = $state(false);
    const providers = $derived(getMediaServerProviders());
    const label = $derived(formatMediaServerPlayLabel(providers));

    $effect(() => {
        void ensureMediaServerProviders();
    });

    async function handleClick() {
        if (loading) return;
        loading = true;
        try {
            const url = await fetchMediaServerDeepLink(mediaItemId);
            if (isSafeHttpUrl(url)) {
                window.open(url, "_blank", "noopener,noreferrer");
            } else {
                toast.error("Couldn't find this in your media server yet.");
            }
        } catch (e) {
            logger.error("Failed to resolve media server deep link", e);
            toast.error("Couldn't open in your media server.");
        } finally {
            loading = false;
        }
    }
</script>

{#if providers && providers.length > 0}
    <Button
        {size}
        variant="default"
        disabled={loading}
        onclick={handleClick}
        class={className}>
        {#if loading}
            <LoaderCircle class="mr-1.5 h-4 w-4 animate-spin" />
        {:else if showPlayIcon}
            <Play class="mr-1.5 h-4 w-4" />
        {/if}
        <span>{label}</span>
        <ExternalLink class="ml-1.5 h-3.5 w-3.5 opacity-80" />
    </Button>
{/if}
