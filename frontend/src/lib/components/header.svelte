<script lang="ts">
    import { onMount } from "svelte";
    import Search from "@lucide/svelte/icons/search";
    import * as Kbd from "#lib/components/ui/kbd/index.js";
    import * as InputGroup from "#lib/components/ui/input-group/index.js";
    import { goto, afterNavigate } from "$app/navigation";
    import { resolve } from "$app/paths";
    import { page } from "$app/state";
    import { getSearchStore } from "#lib/services/search-store.svelte.js";
    import { parseSearchQuery } from "#lib/search-parser.js";

    const searchStore = getSearchStore();

    // Client-only app (ssr = false), so navigator is always available here.
    const modifierKey = (
        (navigator.userAgentData?.platform ?? navigator.platform) ||
        ""
    )
        .toUpperCase()
        .includes("MAC")
        ? "⌘"
        : "^";

    onMount(() => {
        const handleSearch = (e: Event) => {
            const evt = e as CustomEvent<{ query: string }>;
            if (evt.detail.query) {
                inputValue = evt.detail.query;
                inputRef?.focus();
                navigateToSearch();
            }
        };

        // `riven:search` contains a colon, so it can't be a <svelte:window> attribute.
        window.addEventListener("riven:search", handleSearch);
        return () => {
            window.removeEventListener("riven:search", handleSearch);
            clearTimeout(debounceTimer);
        };
    });

    // Local input value state to decouple from URL updates while typing
    let inputValue = $state(page.url.searchParams.get("query") || "");
    let inputRef = $state<HTMLInputElement | null>(null);
    let debounceTimer: ReturnType<typeof setTimeout> | undefined;

    // Sync external URL changes to input, but avoid overwriting while typing
    // We use afterNavigate instead of $effect to avoid state loops
    afterNavigate(() => {
        const urlQuery = page.url.searchParams.get("query") || "";
        // Only update if the value is different and we aren't focused
        // Or if we just navigated to a completely different page/query via link
        if (urlQuery !== inputValue && inputRef !== document.activeElement) {
            inputValue = urlQuery;
        }
    });

    async function navigateToSearch() {
        clearTimeout(debounceTimer);
        // Read directly from local state
        const query = inputValue.trim();
        const currentlyExplore = page.url.pathname === "/explore";

        // Client-first search: Immediately update store if we're on the explore page
        // This avoids waiting for the server round-trip (goto -> load -> data -> effect)
        // and fixes reactivity issues when typing quickly.
        if (currentlyExplore) {
            const parsed = parseSearchQuery(query);
            searchStore.syncQuery(parsed);
        }

        const explorePath = resolve("explore");
        const searchPath = query
            ? `${explorePath}?query=${encodeURIComponent(query)}`
            : explorePath;
        await goto(searchPath, {
            reset: false,
            replace: currentlyExplore
        });
    }

    function handleInput() {
        clearTimeout(debounceTimer);
        debounceTimer = setTimeout(navigateToSearch, 300);
    }

    function onKeydown(e: KeyboardEvent) {
        if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
            e.preventDefault();
            inputRef?.focus();
        }
    }
</script>

<header
    class="from-background/80 pointer-events-none absolute top-0 left-0 z-30 hidden h-20 w-full items-center bg-linear-to-b to-transparent px-4 transition-all duration-500 md:flex md:px-16">
    <div class="pointer-events-auto flex w-full items-center justify-center">
        <div class="mx-auto w-full max-w-lg transition-all duration-300 focus-within:max-w-xl">
            <InputGroup.Root
                class="border-border/60 bg-card/70 focus-within:border-border focus-within:bg-card/90 focus-within:ring-ring/40 hover:bg-card/85 h-11 w-full rounded-full border shadow-lg backdrop-blur-xl transition-all duration-300 focus-within:ring-1">
                <InputGroup.Addon align="inline-start" class="pl-4">
                    <Search class="text-muted-foreground size-4" />
                </InputGroup.Addon>
                <InputGroup.Input
                    bind:ref={inputRef}
                    name="query"
                    placeholder="Search movies, shows, people..."
                    aria-label="Search"
                    bind:value={inputValue}
                    class="placeholder:text-muted-foreground text-sm font-medium"
                    oninput={handleInput}
                    onkeydown={(e) => {
                        if (e.key === "Enter") {
                            e.preventDefault();
                            navigateToSearch();
                        }
                    }}
                    autocomplete="off" />
                <InputGroup.Addon align="inline-end" class="pr-4">
                    <Kbd.Root
                        class="border-border bg-muted/60 text-muted-foreground h-5 min-h-0 px-1.5 text-[10px]"
                        >{modifierKey}K</Kbd.Root>
                </InputGroup.Addon>
            </InputGroup.Root>
        </div>
    </div>
</header>
<svelte:document onkeydown={onKeydown} />
