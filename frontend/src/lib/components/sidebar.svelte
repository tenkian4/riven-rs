<script lang="ts">
    import { can, type Capability } from "#lib/permissions.js";
    import { goto } from "$app/navigation";
    import { resolve } from "$app/paths";
    import { page } from "$app/state";
    import { authClient } from "#lib/auth-client.js";
    import NotificationCenter from "#lib/components/notification-center.svelte";
    import UserAvatar from "#lib/components/user-avatar.svelte";
    import { Button } from "#lib/components/ui/button/index.js";
    import CalendarDays from "@lucide/svelte/icons/calendar-days";
    import FileClock from "@lucide/svelte/icons/file-clock";
    import Activity from "@lucide/svelte/icons/activity";
    import Ban from "@lucide/svelte/icons/ban";
    import History from "@lucide/svelte/icons/history";
    import Home from "@lucide/svelte/icons/home";
    import LayoutDashboard from "@lucide/svelte/icons/layout-dashboard";
    import LogOut from "@lucide/svelte/icons/log-out";
    import Mountain from "@lucide/svelte/icons/mountain";
    import Settings from "@lucide/svelte/icons/settings";
    import Search from "@lucide/svelte/icons/search";
    import Library from "@lucide/svelte/icons/library";
    import Tooltip from "./tooltip.svelte";
    import ThemeSwitcher from "./theme-switcher.svelte";
    import { fly } from "svelte/transition";
    import { cubicOut } from "svelte/easing";
    import { sidebar } from "#lib/stores/global.svelte.js";
    import type { Path } from "$app/types";

    const navItems: Array<{
        href: Path;
        icon: typeof Home;
        label: string;
        adminOnly?: boolean;
        /** Shown only to callers holding this capability. */
        capability?: Capability;
    }> = [
        { href: "", icon: Home, label: "Home" },
        { href: "dashboard", icon: LayoutDashboard, label: "Dashboard" },
        { href: "library", icon: Library, label: "Library" },
        { href: "explore", icon: Search, label: "Explore" },
        { href: "calendar", icon: CalendarDays, label: "Calendar" },
        { href: "settings", icon: Settings, label: "Settings", adminOnly: true },
        { href: "queues", icon: Activity, label: "Queues", adminOnly: true },
        { href: "activity", icon: History, label: "Activity", capability: "RETRY_ITEMS" },
        { href: "blacklist", icon: Ban, label: "Blacklist", capability: "DELETE_ITEMS" },
        { href: "logs", icon: FileClock, label: "Logs", adminOnly: true }
    ];

    let { user } = $props();

    // An account has one handle. `display_username` is the same string with the
    // casing its owner typed; `username` is the lower-cased form sign-in uses.
    const handle = $derived(user?.display_username ?? user?.username ?? "");

    const visibleNavItems = $derived(
        navItems.filter(
            (item) =>
                (!item.adminOnly || can(page.data.permissions, "MANAGE_SETTINGS")) &&
                (!item.capability || can(page.data.permissions, item.capability))
        )
    );

    function isNavActive(href: Path): boolean {
        const target = resolve(href);
        if (href === "") return page.url.pathname === target;
        return page.url.pathname === target || page.url.pathname.startsWith(`${target}/`);
    }

</script>

<aside
    class="bg-sidebar/80 border-sidebar-border z-30 hidden h-screen w-16 flex-col items-center border-r backdrop-blur-md md:flex">
    <div class="flex h-20 w-full items-center justify-center">
        <a
            href={resolve("")}
            aria-label="Riven Home"
            class="sidebar-btn group text-primary hover:bg-primary/15 flex size-11 items-center justify-center rounded-xl transition-all duration-200 hover:shadow-[0_0_18px_color-mix(in_oklab,var(--primary)_35%,transparent)]">
            <Mountain class="sidebar-icon size-6" />
        </a>
    </div>
    <nav class="mt-2 flex flex-col items-center gap-2.5" aria-label="Main Navigation">
        {#each visibleNavItems as item (item.href)}
            {@const active = isNavActive(item.href)}
            <Tooltip side="right" sideOffset={10}>
                {#snippet trigger()}
                    <a
                        data-sveltekit-preload-data={item.label === "Settings" ? false : "hover"}
                        href={resolve(item.href)}
                        class={[
                            "sidebar-btn group relative flex size-11 items-center justify-center rounded-xl transition-all duration-200",
                            active
                                ? "bg-primary/15 text-primary shadow-[0_0_16px_color-mix(in_oklab,var(--primary)_28%,transparent)]"
                                : "text-muted-foreground hover:bg-primary/15 hover:text-primary hover:shadow-[0_0_16px_color-mix(in_oklab,var(--primary)_28%,transparent)]"
                        ]}
                        aria-current={active ? "page" : undefined}>
                        <span
                            aria-hidden="true"
                            class={[
                                "bg-primary absolute -left-2.5 w-1 rounded-r-full transition-all duration-200",
                                active
                                    ? "h-6 opacity-100 shadow-[0_0_8px_var(--primary)]"
                                    : "h-0 opacity-0 group-hover:h-4 group-hover:opacity-75"
                            ]}>
                        </span>
                        <item.icon class="sidebar-icon size-6" />
                        <span class="sr-only">{item.label}</span>
                    </a>
                {/snippet}
                {#snippet content()}
                    <p>
                        {item.label}
                    </p>
                {/snippet}
            </Tooltip>
        {/each}
    </nav>

    <div class="mt-auto flex flex-col items-center gap-2.5 pb-4">
        <NotificationCenter
            variant="ghost"
            side="right"
            align="end"
            class="sidebar-btn group text-muted-foreground hover:bg-primary/15 dark:hover:bg-primary/15 hover:text-primary size-11 rounded-xl transition-all duration-200 hover:shadow-[0_0_16px_color-mix(in_oklab,var(--primary)_28%,transparent)]"
            iconClass="sidebar-icon size-6" />
        <ThemeSwitcher
            class="sidebar-btn group text-muted-foreground hover:bg-primary/15 dark:hover:bg-primary/15 hover:text-primary size-11 rounded-xl transition-all duration-200 hover:shadow-[0_0_16px_color-mix(in_oklab,var(--primary)_28%,transparent)]"
            iconClass="sidebar-icon size-6" />
        {#if user}
            <Tooltip side="right" sideOffset={10}>
                {#snippet trigger()}
                    <a
                        href={resolve("auth")}
                        class="sidebar-btn group flex size-11 cursor-pointer items-center justify-center rounded-xl transition-all duration-200 hover:bg-primary/15 hover:shadow-[0_0_16px_color-mix(in_oklab,var(--primary)_32%,transparent)]"
                        aria-label="Profile">
                        <UserAvatar
                            name={handle}
                            image={user.image}
                            size="md"
                            class="sidebar-icon ring-transparent transition-all duration-200 group-hover:ring-2 group-hover:ring-primary/70" />
                    </a>
                {/snippet}
                {#snippet content()}
                    <p class="font-medium">
                        {handle}
                    </p>
                {/snippet}
            </Tooltip>

            <Tooltip side="right" sideOffset={10}>
                {#snippet trigger()}
                    <Button
                        onclick={async () => {
                            await authClient.signOut();
                            await goto(resolve("auth/login"));
                        }}
                        variant="ghost"
                        size="icon"
                        class="sidebar-btn group text-muted-foreground hover:bg-destructive/15 dark:hover:bg-destructive/15 hover:text-destructive size-11 cursor-pointer rounded-xl transition-all duration-200 hover:shadow-[0_0_16px_color-mix(in_oklab,var(--destructive)_30%,transparent)]"
                        aria-label="Logout">
                        <LogOut class="sidebar-icon size-6" />
                    </Button>
                {/snippet}
                {#snippet content()}
                    <p>Sign out</p>
                {/snippet}
            </Tooltip>
        {:else}
            <a
                href={resolve("auth/login")}
                class="sidebar-btn group flex size-11 cursor-pointer items-center justify-center rounded-xl transition-all duration-200 hover:bg-primary/15 hover:shadow-[0_0_16px_color-mix(in_oklab,var(--primary)_32%,transparent)]"
                aria-label="Login">
                <UserAvatar name="Guest" size="md" class="sidebar-icon" />
            </a>
        {/if}
    </div>
</aside>

{#if sidebar.open}
    <!-- Backdrop -->
    <button
        type="button"
        aria-label="Close sidebar"
        onclick={() => (sidebar.open = false)}
        onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
                sidebar.open = false;
            }
        }}
        class="fixed inset-0 z-40 cursor-default md:hidden">
    </button>

    <!-- Pop-out Menu -->
    <div
        transition:fly={{ y: 10, duration: 200, easing: cubicOut }}
        class="border-border bg-popover/95 text-popover-foreground fixed right-4 bottom-24 z-40 flex max-h-[calc(100vh-8rem)] w-72 max-w-[calc(100vw-2rem)] origin-bottom-right flex-col overflow-y-auto rounded-2xl border shadow-2xl backdrop-blur-xl md:hidden">
        <div class="p-3">
            {#if user}
                <div class="mb-4 flex items-center justify-between px-2">
                    <a
                        href={resolve("auth")}
                        class="flex items-center gap-3"
                        onclick={() => (sidebar.open = false)}>
                        <UserAvatar name={handle} image={user.image} size="sm" />
                        <p class="text-foreground/90 text-sm font-medium">
                            {handle}
                        </p>
                    </a>

                    <div class="flex items-center gap-1">
                        <ThemeSwitcher side="top" align="end" />
                        <Button
                            onclick={async () => {
                                await authClient.signOut();
                                await goto(resolve("auth/login"));
                            }}
                            variant="ghost"
                            size="icon"
                            class="text-muted-foreground hover:text-foreground hover:bg-accent size-8 rounded-full"
                            aria-label="Logout">
                            <LogOut class="size-4" />
                        </Button>
                    </div>
                </div>
            {:else}
                <div class="mb-4 flex items-center justify-between px-2">
                    <a
                        href={resolve("auth/login")}
                        class="flex items-center gap-3"
                        onclick={() => (sidebar.open = false)}>
                        <UserAvatar name="Guest" size="sm" />
                        <p class="text-sm font-medium">Sign in</p>
                    </a>
                    <ThemeSwitcher side="top" align="end" />
                </div>
            {/if}

            <nav class="flex flex-col gap-1" aria-label="Mobile Navigation">
                {#each visibleNavItems as item (item.href)}
                    {@const active = isNavActive(item.href)}
                    <a
                        href={resolve(item.href)}
                        onclick={() => (sidebar.open = false)}
                        class={[
                            "group hover:bg-primary/15 hover:text-primary flex w-full items-center gap-3 rounded-xl px-4 py-2.5 text-sm font-medium transition-all duration-200",
                            active ? "bg-primary/15 text-primary" : "text-muted-foreground"
                        ]}
                        aria-current={active ? "page" : undefined}>
                        <item.icon class="size-5 transition-transform duration-200 group-hover:scale-115" />
                        <span>{item.label}</span>
                    </a>
                {/each}
            </nav>
        </div>
    </div>
{/if}

<style>
    :global(.sidebar-btn .sidebar-icon) {
        transition: transform 220ms cubic-bezier(0.34, 1.56, 0.64, 1);
    }

    :global(.sidebar-btn:hover .sidebar-icon) {
        transform: scale(1.22);
    }

    :global(.sidebar-btn:active .sidebar-icon) {
        transform: scale(0.94);
    }

    @media (prefers-reduced-motion: reduce) {
        :global(.sidebar-btn .sidebar-icon) {
            transition: none;
        }

        :global(.sidebar-btn:hover .sidebar-icon),
        :global(.sidebar-btn:active .sidebar-icon) {
            transform: none;
        }
    }
</style>
