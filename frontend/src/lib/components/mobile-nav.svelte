<script lang="ts">
    import Menu from "@lucide/svelte/icons/menu";
    import X from "@lucide/svelte/icons/x";
    import ChevronLeft from "@lucide/svelte/icons/chevron-left";
    import { Button } from "#lib/components/ui/button/index.js";
    import NotificationCenter from "#lib/components/notification-center.svelte";
    import SearchModal from "#lib/components/search-modal.svelte";
    import { goto } from "$app/navigation";
    import { resolve } from "$app/paths";
    import Search from "@lucide/svelte/icons/search";
    import { page } from "$app/state";
    import { sidebar } from "#lib/stores/global.svelte.js";
    import { cn } from "#lib/utils.js";
    import { fly } from "svelte/transition";
    import { cubicOut } from "svelte/easing";

    interface Props {
        scrollContainer?: HTMLElement | null;
    }

    let { scrollContainer = null }: Props = $props();

    const MAIN_PAGES = [
        "/",
        "/explore",
        "/dashboard",
        "/library",
        "/settings",
        "/calendar",
        "/logs",
        "/queues",
        "/activity",
        "/blacklist",
        "/auth"
    ];

    const isMainPage = $derived(MAIN_PAGES.includes(page.url.pathname));

    let searchModalOpen = $state(false);
    let scrolling = $state(false);
    const hidden = $derived(scrolling && !sidebar.open && !searchModalOpen);

    $effect(() => {
        const target = scrollContainer;
        let idleTimer: ReturnType<typeof setTimeout> | undefined;

        const reveal = () => {
            clearTimeout(idleTimer);
            scrolling = false;
        };

        const handleScroll = () => {
            if (sidebar.open || searchModalOpen) return;
            scrolling = true;
            clearTimeout(idleTimer);
            idleTimer = setTimeout(reveal, 250);
        };

        target?.addEventListener("scroll", handleScroll, { passive: true });
        target?.addEventListener("scrollend", reveal, { passive: true });
        window.addEventListener("scroll", handleScroll, { passive: true });
        window.addEventListener("scrollend", reveal, { passive: true });

        return () => {
            clearTimeout(idleTimer);
            target?.removeEventListener("scroll", handleScroll);
            target?.removeEventListener("scrollend", reveal);
            window.removeEventListener("scroll", handleScroll);
            window.removeEventListener("scrollend", reveal);
        };
    });
</script>

{#if !isMainPage}
    <button type="button"
        transition:fly={{ y: -20, duration: 400, easing: cubicOut }}
        onclick={() => {
            if (history.length > 1) {
                history.back();
            } else {
                goto(resolve(""));
            }
        }}
        aria-label="Go back"
        class="border-border/60 bg-card/80 text-foreground hover:bg-accent fixed top-4 left-4 z-40 flex h-10 w-10 items-center justify-center rounded-full border shadow-lg backdrop-blur-xl transition-all duration-300 active:scale-95 md:hidden">
        <ChevronLeft class="size-5" />
    </button>
{/if}

<div
    transition:fly={{ y: 20, duration: 400, easing: cubicOut }}
    class={cn(
        "fixed right-0 bottom-[calc(1rem+env(safe-area-inset-bottom))] left-0 z-40 flex justify-center px-4 transition-all duration-200 ease-out md:hidden",
        hidden && "pointer-events-none translate-y-24 opacity-0"
    )}>
    <!-- Unified Pill Container -->
    <div
        class="border-border/60 bg-card/85 focus-within:border-border focus-within:ring-ring/40 hover:bg-card flex h-12 w-full max-w-md items-center gap-2 rounded-full border p-1 pl-4 shadow-lg backdrop-blur-xl transition-all duration-300 focus-within:ring-1">
        <!-- Search Icon -->
        <Search class="text-muted-foreground size-4 shrink-0" />

        <!-- Tap-to-search trigger -->
        <button type="button"
            onclick={() => (searchModalOpen = true)}
            aria-label="Open search"
            class="text-muted-foreground h-full flex-1 bg-transparent text-left text-sm font-medium outline-none">
            Search...
        </button>

        <!-- Actions Divider -->
        <div class="bg-border h-5 w-px"></div>

        <!-- Actions -->
        <div class="flex items-center gap-0.5 pr-0.5">
            <NotificationCenter
                variant="ghost"
                side="top"
                align="end"
                sideOffset={20}
                class="text-muted-foreground hover:bg-accent hover:text-foreground flex h-9 w-9 items-center justify-center rounded-full transition-all" />

            <Button
                variant="ghost"
                size="icon"
                aria-label={sidebar.open ? "Close menu" : "Open menu"}
                aria-expanded={sidebar.open}
                class="text-muted-foreground hover:bg-accent hover:text-foreground flex h-9 w-9 items-center justify-center rounded-full transition-all"
                onclick={() => (sidebar.open = !sidebar.open)}>
                <div class="relative flex size-5 items-center justify-center">
                    <div
                        class={[
                            "absolute inset-0 flex items-center justify-center transition-all duration-300 ease-in-out",
                            sidebar.open && "rotate-90 scale-0 opacity-0"
                        ]}>
                        <Menu class="size-5" />
                    </div>
                    <div
                        class={[
                            "absolute inset-0 flex items-center justify-center transition-all duration-300 ease-in-out",
                            !sidebar.open && "-rotate-90 scale-0 opacity-0"
                        ]}>
                        <X class="size-5" />
                    </div>
                </div>
            </Button>
        </div>
    </div>
</div>

<div class="md:hidden">
    <SearchModal
        open={searchModalOpen}
        onclose={() => (searchModalOpen = false)}
        onopen={() => (searchModalOpen = true)} />
</div>
