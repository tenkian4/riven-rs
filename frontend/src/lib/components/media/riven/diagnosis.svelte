<script lang="ts">
    import { page } from "$app/state";
    import { resolve } from "$app/paths";
    import { can } from "#lib/permissions.js";
    import { gqlClient } from "#lib/graphql-client.js";
    import { cn } from "#lib/utils.js";
    import { Button, type ButtonSize } from "#lib/components/ui/button/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import Hint from "#lib/components/hint.svelte";
    import HealthCheck from "#lib/components/media/riven/health-check.svelte";
    import { itemMayHaveFiles } from "#lib/utils/item-health.js";
    import HeartPulse from "@lucide/svelte/icons/heart-pulse";
    import Stethoscope from "@lucide/svelte/icons/stethoscope";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import type { Diagnosis } from "#lib/gql/schema.js";

    /**
     * A button that explains why an item hasn't downloaded: what the last search
     * found, where the candidates were lost, and what to try. Renders nothing for
     * callers who can't act on it, or for an item that is already complete.
     */
    interface Props {
        /** The riven media item id (not a TMDB/TVDB id). */
        itemId: number | string | null | undefined;
        /** Shown in the dialog title; display only. */
        title: string | null | undefined;
        /** The item's state; a completed item has nothing to explain. */
        itemState?: string | null;
        /** Button text; omit for an icon-only button. */
        label?: string;
        size?: ButtonSize;
        class?: string;
        open?: boolean;
        hideTrigger?: boolean;
        /** Optional callback invoked if a follow-up health check removes a broken file. */
        onChanged?: () => void | Promise<void>;
    }

    let {
        itemId,
        title,
        itemState,
        label,
        size = "sm",
        class: className = "",
        open = $bindable(false),
        hideTrigger = false,
        onChanged
    }: Props = $props();

    const QUERY = `
        query Diagnosis($id: Int!) {
            diagnosis(mediaItemId: $id) {
                severity
                headline
                details
                suggestions
                linkedStreams
                usableStreams
                blacklistedStreams
                failedAttempts
                maxAttempts
                funnel {
                    scrapedAt
                    scrapersAsked
                    scrapersFailed
                    scrapersWithResults
                    candidates
                    accepted
                    newStreams
                }
            }
        }
    `;

    let loading = $state(false);
    let error = $state<string | null>(null);
    let result = $state<Diagnosis | null>(null);
    let healthCheckOpen = $state(false);

    const canCheckHealth = $derived(
        itemId != null &&
            can(page.data.permissions, "SCRAPE_ITEMS") &&
            (itemMayHaveFiles(itemState) || result?.headline === "Already downloaded")
    );

    async function load() {
        loading = true;
        error = null;
        try {
            const data = await gqlClient<{ diagnosis: Diagnosis | null }>(QUERY, {
                id: Number(itemId)
            });
            result = data.diagnosis;
        } catch (e) {
            error = e instanceof Error ? e.message : "Couldn't work out why";
        } finally {
            loading = false;
        }
    }

    $effect(() => {
        if (open) void load();
    });

    const tone = $derived(
        result?.severity === "PROBLEM"
            ? "border-red-500/30 bg-red-500/10 text-red-200"
            : result?.severity === "WARNING"
              ? "border-amber-500/30 bg-amber-500/10 text-amber-200"
              : "border-border bg-muted/40"
    );

    const itemQuery = $derived(
        new URLSearchParams({ item: String(itemId), ...(title ? { title } : {}) }).toString()
    );

    const visible = $derived(
        itemId != null &&
            can(page.data.permissions, "RETRY_ITEMS") &&
            itemState?.toLowerCase() !== "completed"
    );
</script>

{#if visible}
    {#if !hideTrigger}
        <Hint label="Explain why {title ?? 'this item'} hasn't downloaded, and what to try">
            <Button
                {size}
                variant="secondary"
                aria-label="Why hasn't {title ?? 'this item'} downloaded?"
                onclick={() => (open = true)}
                class="border-border text-muted-foreground hover:bg-muted hover:text-foreground border bg-transparent {label
                    ? 'px-4'
                    : 'px-2'} {className}">
                <Stethoscope class="h-3.5 w-3.5 {label ? 'mr-1.5' : ''}" />
                {label ?? ""}
            </Button>
        </Hint>
    {/if}

    <Dialog.Root bind:open>
        <Dialog.Content class="sm:max-w-lg">
            <Dialog.Header>
                <Dialog.Title>Why hasn't {title ?? "this item"} downloaded?</Dialog.Title>
                <Dialog.Description>
                    What the last search found and what's stopping it.
                </Dialog.Description>
            </Dialog.Header>

            {#if loading && !result}
                <div class="text-muted-foreground flex items-center gap-2 text-sm">
                    <LoaderCircle class="h-4 w-4 animate-spin" /> Working it out…
                </div>
            {:else if error}
                <div class="rounded-md border border-red-500/30 bg-red-500/10 px-3 py-2 text-sm text-red-200">
                    {error}
                </div>
            {:else if result}
                <div class={cn("rounded-md border px-3 py-2", tone)}>
                    <p class="font-medium">{result.headline}</p>
                    {#each result.details as line (line)}
                        <p class="mt-1 text-sm opacity-90">{line}</p>
                    {/each}
                </div>

                {#if result.funnel}
                    {@const f = result.funnel}
                    <div>
                        <p class="text-muted-foreground mb-1.5 text-xs uppercase tracking-wide">
                            Last search
                        </p>
                        <ol class="flex flex-col gap-1 text-sm">
                            <li class="flex justify-between gap-3">
                                <span>Scrapers asked</span>
                                <span class="font-mono">{f.scrapersAsked}</span>
                            </li>
                            <li class="flex justify-between gap-3">
                                <span>…that didn't answer</span>
                                <span class={cn("font-mono", f.scrapersFailed > 0 && "text-amber-300")}>
                                    {f.scrapersFailed}
                                </span>
                            </li>
                            <li class="flex justify-between gap-3">
                                <span>Releases returned</span>
                                <span class={cn("font-mono", f.candidates === 0 && "text-amber-300")}>
                                    {f.candidates}
                                </span>
                            </li>
                            <li class="flex justify-between gap-3">
                                <span>…that passed ranking</span>
                                <span
                                    class={cn(
                                        "font-mono",
                                        f.candidates > 0 && f.accepted === 0 && "text-amber-300"
                                    )}>
                                    {f.accepted}
                                </span>
                            </li>
                            <li class="flex justify-between gap-3">
                                <span>…not blacklisted</span>
                                <span
                                    class={cn(
                                        "font-mono",
                                        result.linkedStreams > 0 &&
                                            result.usableStreams === 0 &&
                                            "text-amber-300"
                                    )}>
                                    {result.usableStreams}
                                </span>
                            </li>
                        </ol>
                    </div>
                {/if}

                {#if result.suggestions.length > 0}
                    <div>
                        <p class="text-muted-foreground mb-1.5 text-xs uppercase tracking-wide">
                            What to try
                        </p>
                        <ul class="flex list-disc flex-col gap-1 pl-5 text-sm">
                            {#each result.suggestions as line (line)}
                                <li>{line}</li>
                            {/each}
                        </ul>
                    </div>
                {/if}

                <div class="flex flex-wrap items-center gap-x-4 gap-y-2 text-sm">
                    <a
                        class="text-primary underline"
                        href="{resolve('/(protected)/activity')}?{itemQuery}">What happened to it</a>
                    {#if result.blacklistedStreams > 0}
                        <a
                            class="text-primary underline"
                            href="{resolve('/(protected)/blacklist')}?{itemQuery}">
                            Its {result.blacklistedStreams} blacklisted
                            {result.blacklistedStreams === 1 ? "release" : "releases"}
                        </a>
                    {/if}
                    {#if canCheckHealth}
                        <Button
                            size="sm"
                            variant="outline"
                            onclick={() => {
                                open = false;
                                healthCheckOpen = true;
                            }}
                            class="ml-auto h-7 gap-1.5 px-2.5 text-xs">
                            <HeartPulse class="h-3.5 w-3.5" />
                            Check file health
                        </Button>
                    {/if}
                </div>
            {:else}
                <p class="text-muted-foreground text-sm">This item no longer exists.</p>
            {/if}
        </Dialog.Content>
    </Dialog.Root>

    {#if canCheckHealth}
        <HealthCheck
            hideTrigger
            alwaysShow
            bind:open={healthCheckOpen}
            {itemId}
            {title}
            {onChanged} />
    {/if}
{/if}
