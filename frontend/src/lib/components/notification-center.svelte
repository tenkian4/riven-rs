<script lang="ts">
    import { notificationStore, type Notification } from "#lib/stores/notifications.svelte.js";
    import { onMount, onDestroy } from "svelte";
    import { goto } from "$app/navigation";
    import { resolve } from "$app/paths";
    import { page } from "$app/state";
    import { can } from "#lib/permissions.js";
    import * as Popover from "#lib/components/ui/popover/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import AlertTriangle from "@lucide/svelte/icons/alert-triangle";
    import ArrowRight from "@lucide/svelte/icons/arrow-right";
    import Bell from "@lucide/svelte/icons/bell";
    import BellRing from "@lucide/svelte/icons/bell-ring";
    import Check from "@lucide/svelte/icons/check";
    import CheckCheck from "@lucide/svelte/icons/check-check";
    import Film from "@lucide/svelte/icons/film";
    import Search from "@lucide/svelte/icons/search";
    import Trash2 from "@lucide/svelte/icons/trash-2";
    import Tv from "@lucide/svelte/icons/tv";
    import X from "@lucide/svelte/icons/x";
    import Tooltip from "./tooltip.svelte";
    import { toast } from "svelte-sonner";
    import { cn } from "#lib/utils.js";
    import { relativeTime } from "#lib/helpers.js";

    type FilterTab = "all" | "unread" | "movies" | "shows" | "alerts";

    let open = $state(false);
    let activeFilter = $state<FilterTab>("all");
    let searchQuery = $state("");

    const canViewActivity = $derived(can(page.data.permissions, "RETRY_ITEMS"));

    // Deduplicated notifications carry a stable dedupeKey. Passing that as the
    // toast `id` makes svelte-sonner update the existing toast in-place rather
    // than mounting a new animated node.
    function handleBatchAdded(batch: readonly Notification[]) {
        for (const n of batch) {
            const description = n.message;
            const opts = {
                description,
                duration: 5000,
                ...(n.dedupeKey !== null ? { id: n.dedupeKey } : {})
            };
            if (n.severity === "error") toast.error(n.title, opts);
            else if (n.severity === "warning") toast.warning(n.title, opts);
            else toast.success(n.title, opts);
        }
    }

    onMount(() => {
        notificationStore.onBatchAdded = handleBatchAdded;
        notificationStore.connect();
    });

    onDestroy(() => {
        notificationStore.onBatchAdded = null;
        notificationStore.disconnect();
    });

    const alertCount = $derived(
        notificationStore.notifications.filter((n) => n.severity !== "success").length
    );

    const filteredNotifications = $derived.by(() => {
        const q = searchQuery.trim().toLowerCase();
        return notificationStore.notifications.filter((n) => {
            if (activeFilter === "unread" && n.read) return false;
            if (activeFilter === "movies" && n.type !== "movie") return false;
            if (
                activeFilter === "shows" &&
                n.type !== "show" &&
                n.type !== "season" &&
                n.type !== "episode"
            ) {
                return false;
            }
            if (activeFilter === "alerts" && n.severity === "success") return false;
            if (
                q &&
                !n.title.toLowerCase().includes(q) &&
                !n.message.toLowerCase().includes(q) &&
                !n.type.toLowerCase().includes(q)
            ) {
                return false;
            }
            return true;
        });
    });

    const filterTabs = $derived<Array<{ id: FilterTab; label: string; count?: number }>>([
        { id: "all", label: "All", count: notificationStore.notifications.length },
        { id: "unread", label: "Unread", count: notificationStore.unreadCount },
        { id: "movies", label: "Movies" },
        { id: "shows", label: "Shows" },
        { id: "alerts", label: "Alerts", count: alertCount }
    ]);

    function getNodeClass(notification: Notification): string {
        if (notification.severity === "error") {
            return "bg-destructive shadow-[0_0_10px_var(--destructive)]";
        }
        if (notification.severity === "warning") {
            return "bg-amber-400 shadow-[0_0_10px_rgba(251,191,36,0.65)]";
        }
        if (notification.read) {
            return "bg-muted-foreground/40";
        }
        if (notification.type === "movie") {
            return "bg-primary shadow-[0_0_10px_var(--primary)]";
        }
        return "bg-chart-2 shadow-[0_0_10px_var(--chart-2)]";
    }

    function getTypeBadgeClass(notification: Notification): string {
        if (notification.severity === "error") {
            return "bg-destructive/15 text-destructive border-destructive/30";
        }
        if (notification.severity === "warning") {
            return "bg-amber-500/15 text-amber-400 border-amber-500/30";
        }
        if (notification.type === "movie") {
            return "bg-primary/15 text-primary border-primary/30";
        }
        return "bg-accent/60 text-accent-foreground border-border";
    }

    // TMDB has no separate "episode" root id — a season/episode notification's
    // tmdbId is already the id of the show it belongs to, so every type maps
    // to a `/details/media/{tmdbId}/{mediaType}` link, "show"/"season"/
    // "episode" all landing on the same show page "movie" would.
    function detailsHref(notification: Notification): string | null {
        const mediaType = notification.type === "movie" ? "movie" : "tv";
        if (notification.tmdbId) {
            return resolve(`details/media/${notification.tmdbId}/${mediaType}`);
        }
        // Shows/seasons/episodes are frequently TVDB-only — no TMDB match at
        // all — so tmdbId alone would leave most TV notifications
        // unclickable. `?indexer=tvdb` tells the details route to resolve
        // the id as a TVDB id instead, same as the rest of the app does for
        // TVDB-sourced content (see list-item.svelte).
        if (notification.tvdbId) {
            return resolve(`details/media/${notification.tvdbId}/${mediaType}?indexer=tvdb`);
        }
        return null;
    }

    function handleNotificationClick(notification: Notification) {
        notificationStore.markAsRead(notification.id);
        const href = detailsHref(notification);
        if (href) {
            open = false;
            goto(href);
        }
    }

    function handleMarkAsRead(id: string) {
        notificationStore.markAsRead(id);
    }

    function handleMarkAllAsRead() {
        notificationStore.markAllAsRead();
    }

    function handleClearAll() {
        notificationStore.clear();
    }

    function handleClose() {
        open = false;
    }

    function handleRemove(id: string) {
        notificationStore.remove(id);
    }

    let {
        class: className,
        iconClass = "",
        variant = "outline",
        side = "bottom",
        align = "end",
        sideOffset = 10
    } = $props<{
        class?: string;
        iconClass?: string;
        variant?: "default" | "destructive" | "outline" | "secondary" | "ghost" | "link";
        side?: "top" | "right" | "bottom" | "left";
        align?: "start" | "center" | "end";
        sideOffset?: number;
    }>();
</script>

<Popover.Root bind:open>
    <Popover.Trigger>
        {#snippet child({ props })}
            <Button
                {variant}
                size="icon"
                aria-label="Notifications{notificationStore.unreadCount > 0
                    ? ` (${notificationStore.unreadCount} unread)`
                    : ''}"
                {...props}
                class={cn("relative h-10 w-10 cursor-pointer", className)}>
                {#if notificationStore.unreadCount > 0}
                    <BellRing class={cn("text-primary fill-primary/10 size-5", iconClass)} />
                    <span
                        class="bg-primary text-primary-foreground pointer-events-none absolute -top-0.5 -right-0.5 flex h-4.5 min-w-4.5 items-center justify-center rounded-full px-1 font-mono text-[10px] leading-none font-bold shadow-sm">
                        {notificationStore.unreadCount > 9 ? "9+" : notificationStore.unreadCount}
                    </span>
                {:else}
                    <Bell class={cn("size-5", iconClass)} />
                {/if}
            </Button>
        {/snippet}
    </Popover.Trigger>
    <Popover.Content
        class="border-primary/25 bg-popover/95 text-popover-foreground relative w-[460px] max-w-[calc(100vw-1.5rem)] overflow-hidden rounded-2xl border p-0 shadow-2xl backdrop-blur-2xl"
        {side}
        {align}
        {sideOffset}>
        <!-- Subtle luminous top accent hairline -->
        <div
            aria-hidden="true"
            class="via-primary/80 pointer-events-none absolute inset-x-10 top-0 h-px bg-linear-to-r from-transparent to-transparent">
        </div>

        <div class="flex flex-col">
            <!-- Header -->
            <div class="flex items-center justify-between gap-2 px-4 pt-4 pb-3">
                <div class="flex items-center gap-2.5">
                    <h3 class="text-foreground text-base font-bold tracking-tight">
                        Notifications
                    </h3>
                    {#if notificationStore.unreadCount > 0}
                        <span
                            class="bg-primary/15 text-primary rounded-full px-2 py-0.5 font-mono text-[11px] font-semibold tabular-nums">
                            {notificationStore.unreadCount} unread
                        </span>
                    {/if}
                </div>
                <div class="flex items-center gap-1">
                    {#if notificationStore.unreadCount > 0}
                        <Tooltip>
                            {#snippet trigger()}
                                <Button
                                    variant="ghost"
                                    size="sm"
                                    aria-label="Mark all as read"
                                    class="text-muted-foreground hover:text-foreground h-7 gap-1 px-2 text-xs"
                                    onclick={handleMarkAllAsRead}>
                                    <CheckCheck class="size-3.5" />
                                    <span class="hidden sm:inline">Read all</span>
                                </Button>
                            {/snippet}
                            {#snippet content()}
                                <p>Mark all as read</p>
                            {/snippet}
                        </Tooltip>
                    {/if}
                    {#if notificationStore.notifications.length > 0}
                        <Tooltip>
                            {#snippet trigger()}
                                <Button
                                    variant="ghost"
                                    size="icon"
                                    aria-label="Clear all notifications"
                                    class="text-muted-foreground hover:text-destructive h-7 w-7"
                                    onclick={handleClearAll}>
                                    <Trash2 class="size-3.5" />
                                </Button>
                            {/snippet}
                            {#snippet content()}
                                <p>Clear all</p>
                            {/snippet}
                        </Tooltip>
                    {/if}
                    <Tooltip>
                        {#snippet trigger()}
                            <Button
                                variant="ghost"
                                size="icon"
                                aria-label="Close notifications"
                                class="text-muted-foreground hover:text-foreground h-7 w-7"
                                onclick={handleClose}>
                                <X class="size-3.5" />
                            </Button>
                        {/snippet}
                        {#snippet content()}
                            <p>Close</p>
                        {/snippet}
                    </Tooltip>
                </div>
            </div>

            <!-- Inline Search + Filter Pills -->
            <div class="border-border/60 space-y-2.5 border-b px-4 pb-3">
                <div class="relative">
                    <Search
                        class="text-muted-foreground pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2" />
                    <Input
                        type="search"
                        aria-label="Filter notifications"
                        placeholder="Filter notifications…"
                        bind:value={searchQuery}
                        class="bg-background/60 border-border/70 h-8 pr-7 pl-8 text-xs" />
                    {#if searchQuery}
                        <button
                            type="button"
                            aria-label="Clear search"
                            onclick={() => (searchQuery = "")}
                            class="text-muted-foreground hover:text-foreground absolute top-1/2 right-2 -translate-y-1/2">
                            <X class="size-3.5" />
                        </button>
                    {/if}
                </div>

                <div class="flex flex-wrap items-center gap-1.5">
                    {#each filterTabs as tab (tab.id)}
                        {@const selected = activeFilter === tab.id}
                        <button
                            type="button"
                            onclick={() => (activeFilter = tab.id)}
                            class={cn(
                                "inline-flex items-center gap-1 rounded-lg border px-2.5 py-1 text-xs font-medium transition-colors",
                                selected
                                    ? "border-primary/40 bg-primary/15 text-primary"
                                    : "border-border/60 bg-muted/30 text-muted-foreground hover:bg-muted/60 hover:text-foreground"
                            )}>
                            <span>{tab.label}</span>
                            {#if tab.count !== undefined && tab.count > 0}
                                <span
                                    class={cn(
                                        "font-mono text-[10px] tabular-nums",
                                        selected ? "text-primary" : "text-muted-foreground/80"
                                    )}>
                                    {tab.count}
                                </span>
                            {/if}
                        </button>
                    {/each}
                </div>
            </div>

            <!-- Timeline Feed -->
            <div class="notification-scroll max-h-[min(28rem,calc(100vh-18rem))] overflow-y-auto px-4 py-3">
                {#if filteredNotifications.length === 0}
                    <div class="flex flex-col items-center justify-center py-12 text-center">
                        <div
                            class="border-border/60 bg-muted/25 mb-3 flex size-12 items-center justify-center rounded-2xl border">
                            <Bell class="text-muted-foreground/60 size-6" />
                        </div>
                        <p class="text-foreground text-sm font-medium">
                            {notificationStore.notifications.length === 0
                                ? "No notifications yet"
                                : "No matching notifications"}
                        </p>
                        <p class="text-muted-foreground mt-1 text-xs">
                            {notificationStore.notifications.length === 0
                                ? "Completed downloads and alerts will appear here live."
                                : "Try clearing your search or switching filter tabs."}
                        </p>
                    </div>
                {:else}
                    {#snippet timelineCardContent(notification: Notification)}
                        <div class="flex items-start justify-between gap-2">
                            <div class="min-w-0 flex-1 space-y-1.5">
                                <div class="flex items-center justify-between gap-2">
                                    <div class="flex min-w-0 items-center gap-1.5">
                                        {#if notification.severity !== "success"}
                                            <AlertTriangle
                                                class={cn(
                                                    "size-3.5 shrink-0",
                                                    notification.severity === "error"
                                                        ? "text-destructive"
                                                        : "text-amber-400"
                                                )} />
                                        {:else if notification.type === "movie"}
                                            <Film class="text-primary size-3.5 shrink-0" />
                                        {:else}
                                            <Tv class="text-muted-foreground size-3.5 shrink-0" />
                                        {/if}
                                        <p
                                            class={cn(
                                                "truncate text-sm leading-snug",
                                                notification.read
                                                    ? "text-foreground/80 font-medium"
                                                    : "text-foreground font-semibold"
                                            )}>
                                            {notification.title}
                                        </p>
                                    </div>
                                    <span
                                        class="text-muted-foreground shrink-0 font-mono text-[11px] tabular-nums">
                                        {relativeTime(notification.timestamp)}
                                    </span>
                                </div>

                                <p class="text-muted-foreground text-xs leading-relaxed">
                                    {notification.message}
                                </p>

                                <div class="flex items-center justify-between gap-2 pt-0.5">
                                    <div class="flex items-center gap-1.5">
                                        <span
                                            class={cn(
                                                "inline-flex items-center rounded-md border px-1.5 py-0.5 font-mono text-[10px] font-semibold tracking-wider uppercase",
                                                getTypeBadgeClass(notification)
                                            )}>
                                            {notification.severity !== "success"
                                                ? notification.severity
                                                : notification.type}
                                        </span>
                                        {#if notification.count > 1}
                                            <span
                                                class="bg-muted text-muted-foreground rounded-md px-1.5 py-0.5 font-mono text-[10px] font-semibold tabular-nums">
                                                ×{notification.count}
                                            </span>
                                        {/if}
                                    </div>

                                    <div
                                        class="flex items-center gap-0.5 opacity-80 transition-opacity group-hover/notif:opacity-100">
                                        {#if !notification.read}
                                            <Tooltip>
                                                {#snippet trigger()}
                                                    <Button
                                                        variant="ghost"
                                                        size="icon"
                                                        aria-label="Mark as read"
                                                        class="text-muted-foreground hover:text-primary size-6 rounded-md"
                                                        onclick={(event) => {
                                                            event.stopPropagation();
                                                            handleMarkAsRead(notification.id);
                                                        }}
                                                        onkeydown={(event) =>
                                                            event.stopPropagation()}>
                                                        <Check class="size-3.5" />
                                                    </Button>
                                                {/snippet}
                                                {#snippet content()}
                                                    <p>Mark as read</p>
                                                {/snippet}
                                            </Tooltip>
                                        {/if}
                                        <Tooltip>
                                            {#snippet trigger()}
                                                <Button
                                                    variant="ghost"
                                                    size="icon"
                                                    aria-label="Remove notification"
                                                    class="text-muted-foreground hover:text-destructive size-6 rounded-md"
                                                    onclick={(event) => {
                                                        event.stopPropagation();
                                                        handleRemove(notification.id);
                                                    }}
                                                    onkeydown={(event) => event.stopPropagation()}>
                                                    <Trash2 class="size-3.5" />
                                                </Button>
                                            {/snippet}
                                            {#snippet content()}
                                                <p>Remove</p>
                                            {/snippet}
                                        </Tooltip>
                                    </div>
                                </div>
                            </div>
                        </div>
                    {/snippet}

                    <div class="relative pl-6">
                        <!-- Vertical timeline rail -->
                        <div
                            aria-hidden="true"
                            class="bg-border/70 absolute top-3 bottom-3 left-2 w-px">
                        </div>

                        <div class="flex flex-col gap-2.5">
                            {#each filteredNotifications as notification (notification.id)}
                                {const href = $derived(detailsHref(notification))}
                                <div class="group/notif relative">
                                    <!-- Glowing timeline node -->
                                    <span
                                        aria-hidden="true"
                                        class={cn(
                                            "ring-popover absolute top-4 -left-[20.5px] z-10 size-2.5 rounded-full ring-4 transition-transform duration-200 group-hover/notif:scale-125",
                                            getNodeClass(notification)
                                        )}>
                                    </span>

                                    {#if href}
                                        <!-- biome-ignore lint/a11y/useSemanticElements: timelineCardContent renders its own <button>s (mark-as-read, remove) so this container cannot be a native <button>. -->
                                        <div
                                            role="button"
                                            tabindex={0}
                                            onclick={() => handleNotificationClick(notification)}
                                            onkeydown={(event) => {
                                                if (event.key === "Enter" || event.key === " ") {
                                                    event.preventDefault();
                                                    handleNotificationClick(notification);
                                                }
                                            }}
                                            class={cn(
                                                "cursor-pointer rounded-xl border p-3 transition-all duration-150",
                                                notification.severity === "error"
                                                    ? "border-destructive/35 bg-destructive/8 hover:border-destructive/60"
                                                    : !notification.read
                                                      ? "border-primary/25 bg-card/80 hover:border-primary/50 hover:bg-card"
                                                      : "border-border/50 bg-card/40 hover:border-border hover:bg-card/70"
                                            )}>
                                            {@render timelineCardContent(notification)}
                                        </div>
                                    {:else}
                                        <div
                                            class={cn(
                                                "rounded-xl border p-3 transition-colors",
                                                notification.severity === "error"
                                                    ? "border-destructive/35 bg-destructive/8"
                                                    : !notification.read
                                                      ? "border-primary/25 bg-card/80"
                                                      : "border-border/50 bg-card/40"
                                            )}>
                                            {@render timelineCardContent(notification)}
                                        </div>
                                    {/if}
                                </div>
                            {/each}
                        </div>
                    </div>
                {/if}
            </div>

            <!-- Footer Status & Activity Link -->
            <div
                class="border-border/60 bg-muted/20 flex items-center justify-between gap-2 border-t px-4 py-2.5">
                <div class="flex items-center gap-2">
                    {#if notificationStore.connectionStatus === "error"}
                        <span class="bg-destructive size-2 rounded-full"></span>
                        <span class="text-destructive font-mono text-[11px]">Disconnected</span>
                        <Button
                            variant="outline"
                            size="sm"
                            class="h-6 px-2 text-[11px]"
                            onclick={() => notificationStore.reconnect()}>
                            Reconnect
                        </Button>
                    {:else if notificationStore.connectionStatus === "connecting"}
                        <span class="bg-amber-400 size-2 animate-pulse rounded-full"></span>
                        <span class="text-muted-foreground font-mono text-[11px]">Connecting…</span>
                    {:else}
                        <span class="bg-emerald-500 size-2 rounded-full shadow-[0_0_8px_rgba(16,185,129,0.7)]"></span>
                        <span class="text-muted-foreground font-mono text-[11px]">Live stream</span>
                    {/if}
                </div>

                {#if canViewActivity}
                    <a
                        href={resolve("activity")}
                        onclick={() => (open = false)}
                        class="text-primary hover:text-primary/80 inline-flex items-center gap-1 text-xs font-semibold transition-colors">
                        Activity log
                        <ArrowRight class="size-3.5" />
                    </a>
                {/if}
            </div>
        </div>
    </Popover.Content>
</Popover.Root>

<style>
    /* app.css hides scrollbars globally (`::-webkit-scrollbar { display:
       none }` with no scoping selector) — fine for drag/wheel-scrolled
       carousels elsewhere, but this list needs a visible indicator that
       there's more to scroll to. Overridden here rather than in app.css so
       the global behavior elsewhere is untouched. */
    .notification-scroll {
        scrollbar-width: thin;
    }

    .notification-scroll::-webkit-scrollbar {
        display: block;
        width: 6px;
    }

    .notification-scroll::-webkit-scrollbar-track {
        background: transparent;
    }

    .notification-scroll::-webkit-scrollbar-thumb {
        background-color: color-mix(in oklab, var(--muted-foreground) 30%, transparent);
        border-radius: 3px;
    }

    .notification-scroll::-webkit-scrollbar-thumb:hover {
        background-color: color-mix(in oklab, var(--muted-foreground) 50%, transparent);
    }
</style>
