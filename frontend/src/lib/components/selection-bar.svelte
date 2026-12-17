<script lang="ts">
    import type { Component, Snippet } from "svelte";
    import { fly } from "svelte/transition";
    import { cubicOut } from "svelte/easing";
    import { page } from "$app/state";
    import { toast } from "svelte-sonner";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as AlertDialog from "#lib/components/ui/alert-dialog/index.js";
    import { can } from "#lib/permissions.js";
    import { cn } from "#lib/utils.js";
    import type { ItemStore } from "#lib/stores/library-items.svelte.js";
    import {
        resetItems,
        retryItems,
        removeItems,
        setItemsPaused
    } from "#lib/services/library-mutations.js";
    import { pinMediaItems, unpinMediaItems } from "#lib/services/pin.js";
    import ListChecks from "@lucide/svelte/icons/list-checks";
    import Loading2Circle from "@lucide/svelte/icons/loader-2";
    import Pause from "@lucide/svelte/icons/pause";
    import Pin from "@lucide/svelte/icons/pin";
    import PinOff from "@lucide/svelte/icons/pin-off";
    import Play from "@lucide/svelte/icons/play";
    import Trash from "@lucide/svelte/icons/trash";
    import X from "@lucide/svelte/icons/x";

    interface Props {
        store: ItemStore;
        /** Called after an action succeeds, to refresh whatever lists the items. */
        onDone: () => unknown | Promise<unknown>;
        /** Extra controls next to the count, e.g. "Select all N matching". */
        extra?: Snippet;
        /** What the selected things are called in the dialogs. */
        noun?: { one: string; many: string };
    }

    let { store, onDone, extra, noun = { one: "item", many: "items" } }: Props = $props();

    // Each action is shown only if the caller holds its capability, as the API
    // gates it, so the bar can't offer something the server would refuse.
    const canReset = $derived(can(page.data.permissions, "RESET_ITEMS"));
    const canRetry = $derived(can(page.data.permissions, "RETRY_ITEMS"));
    const canPause = $derived(can(page.data.permissions, "PAUSE_ITEMS"));
    const canDelete = $derived(can(page.data.permissions, "DELETE_ITEMS"));
    const canPin = $derived(can(page.data.permissions, "MANAGE_SETTINGS"));

    let actionInProgress = $state(false);
    // Reset and Remove are confirmed first: they change a lot at once and Remove
    // can't be undone. Retry and Pause are harmless to repeat.
    let pendingAction = $state<"reset" | "remove" | null>(null);

    const count = (n: number) => `${n.toLocaleString()} ${n === 1 ? noun.one : noun.many}`;

    /** Run one bulk action on the selection, then clear it and refresh. */
    async function perform(run: (ids: number[]) => Promise<string>) {
        actionInProgress = true;
        try {
            toast.success(await run(store.items));
            store.clear();
            await onDone();
        } catch (e) {
            if (e instanceof Error) toast.error(`Error: ${e.message}`);
            else toast.error("An unknown error occurred");
        } finally {
            actionInProgress = false;
            pendingAction = null;
        }
    }

    const doReset = () =>
        perform(async (ids) => {
            const n = await resetItems(ids);
            return n > 0 ? `Reset ${count(n)}` : "No matching items were reset";
        });
    const doRetry = () =>
        perform(async (ids) => {
            const n = await retryItems(ids);
            return n > 0 ? `Marked ${count(n)} for retry` : "No matching items were marked for retry";
        });
    const doPause = (paused: boolean) =>
        perform(async (ids) => {
            const n = await setItemsPaused(ids, paused);
            return n > 0
                ? `${paused ? "Paused" : "Resumed"} ${count(n)}`
                : `No matching items were ${paused ? "paused" : "resumed"}`;
        });
    const doRemove = () =>
        perform(async (ids) => {
            await removeItems(ids);
            return `Removed ${count(ids.length)}`;
        });
    const doPin = () =>
        perform(async (ids) => {
            const res = await pinMediaItems(ids);
            return res.affectedCount > 0
                ? `Queued ${res.affectedCount} ${res.affectedCount === 1 ? "file" : "files"} to pin`
                : "Selected items are already pinned or have no downloaded files";
        });
    const doUnpin = () =>
        perform(async (ids) => {
            const res = await unpinMediaItems(ids);
            return res.affectedCount > 0
                ? `Unpinned ${res.affectedCount} ${res.affectedCount === 1 ? "file" : "files"}`
                : "No pinned files found in selection";
        });
</script>

{#snippet actionButton(
    label: string,
    icon: { component: Component },
    onClick: () => unknown,
    variant: "default" | "destructive" = "default"
)}
    <Button
        variant="ghost"
        size="sm"
        disabled={actionInProgress}
        onclick={onClick}
        class={cn(
            "h-9 gap-2 rounded-xl px-3 transition-all",
            variant === "destructive"
                ? "hover:bg-destructive/15 hover:text-destructive"
                : "hover:bg-accent"
        )}>
        {#if actionInProgress}
            <Loading2Circle class="h-3.5 w-3.5 animate-spin" />
        {:else}
            <icon.component class="h-3.5 w-3.5" />
        {/if}
        {label}
    </Button>
{/snippet}

{#if store.count > 0}
    <div
        transition:fly={{ y: 100, duration: 400, easing: cubicOut }}
        class="border-border bg-popover/90 text-popover-foreground fixed bottom-24 left-1/2 z-40 flex max-w-[calc(100vw-1rem)] -translate-x-1/2 flex-wrap items-center justify-center gap-2 rounded-3xl border p-2 shadow-2xl backdrop-blur-xl sm:pl-4 md:bottom-8">
        <div class="flex items-center gap-3 sm:mr-4">
            <div
                class="bg-primary/20 text-primary flex h-8 min-w-8 items-center justify-center rounded-xl px-2 text-sm font-bold">
                {store.count.toLocaleString()}
            </div>
            <span class="text-muted-foreground text-sm font-medium">Selected</span>
            {@render extra?.()}
        </div>

        <div class="bg-border mx-1 hidden h-8 w-px sm:block"></div>

        <div class="flex flex-wrap items-center gap-1">
            {#if canReset}
                {@render actionButton("Reset", { component: ListChecks }, () => {
                    pendingAction = "reset";
                })}
            {/if}
            {#if canRetry}
                {@render actionButton("Retry", { component: Loading2Circle }, doRetry)}
            {/if}
            {#if canPause}
                {@render actionButton("Pause", { component: Pause }, () => doPause(true))}
                {@render actionButton("Resume", { component: Play }, () => doPause(false))}
            {/if}
            {#if canPin}
                {@render actionButton("Pin", { component: Pin }, doPin)}
                {@render actionButton("Unpin", { component: PinOff }, doUnpin)}
            {/if}
            {#if canDelete}
                {@render actionButton(
                    "Remove",
                    { component: Trash },
                    () => {
                        pendingAction = "remove";
                    },
                    "destructive"
                )}
            {/if}

            <div class="bg-border mx-1 h-8 w-px"></div>

            <Button
                variant="ghost"
                size="icon"
                aria-label="Clear selection"
                class="hover:bg-accent h-9 w-9 rounded-xl"
                onclick={() => store.clear()}>
                <X class="h-4 w-4" />
            </Button>
        </div>
    </div>
{/if}

<AlertDialog.Root
    open={pendingAction !== null}
    onOpenChange={(isOpen) => {
        if (!isOpen && !actionInProgress) pendingAction = null;
    }}>
    <AlertDialog.Content>
        <AlertDialog.Header>
            <AlertDialog.Title>
                {pendingAction === "remove" ? "Remove" : "Reset"}
                {count(store.count)}?
            </AlertDialog.Title>
            <AlertDialog.Description>
                {#if pendingAction === "remove"}
                    They are deleted from Riven, and would have to be requested again. This can't be
                    undone.
                {:else}
                    They go back to Indexed and are searched for again from scratch.
                {/if}
            </AlertDialog.Description>
        </AlertDialog.Header>
        <AlertDialog.Footer>
            <AlertDialog.Cancel disabled={actionInProgress}>Cancel</AlertDialog.Cancel>
            <AlertDialog.Action
                disabled={actionInProgress}
                class={pendingAction === "remove"
                    ? "bg-destructive text-destructive-foreground hover:bg-destructive/90"
                    : ""}
                onclick={(event: MouseEvent) => {
                    // Keep the dialog open until the action finishes.
                    event.preventDefault();
                    if (pendingAction === "remove") doRemove();
                    else doReset();
                }}>
                {pendingAction === "remove" ? "Remove" : "Reset"}
            </AlertDialog.Action>
        </AlertDialog.Footer>
    </AlertDialog.Content>
</AlertDialog.Root>
