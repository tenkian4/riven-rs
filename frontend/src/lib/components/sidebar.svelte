<script lang="ts">
    import { can, type Capability } from "#lib/permissions.js";
    import { goto } from "$app/navigation";
    import { resolve } from "$app/paths";
    import { page } from "$app/state";
    import { authClient } from "#lib/auth-client.js";
    import NotificationCenter from "#lib/components/notification-center.svelte";
    import * as Avatar from "#lib/components/ui/avatar/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { getInitials } from "#lib/utils.js";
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
    import User from "@lucide/svelte/icons/user";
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
        { href: "auth", icon: User, label: "Profile" },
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
    class="bg-sidebar/80 border-sidebar-border z-30 hidden h-screen w-14 flex-col items-center border-r backdrop-blur-md md:flex">
    <div class="flex h-20 w-full items-center justify-center">
        <div class="text-primary flex items-center justify-center">
            <Mountain class="size-5" />
        </div>
    </div>
    <nav class="mt-2 flex flex-col items-center gap-3.5" aria-label="Main Navigation">
        {#each visibleNavItems as item (item.href)}
            {@const active = isNavActive(item.href)}
            <Tooltip>
                {#snippet trigger()}
                    <a
                        data-sveltekit-preload-data={item.label === "Settings" ? false : "hover"}
                        href={resolve(item.href)}
                        class={[
                            "hover:bg-accent/80 group relative flex h-10 w-10 items-center justify-center rounded-md transition-colors",
                            active ? "bg-accent text-primary" : "text-muted-foreground hover:text-foreground"
                        ]}
                        aria-current={active ? "page" : undefined}>
                        <item.icon class="size-5" />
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

    <div class="mt-auto flex flex-col items-center gap-3.5 pb-4">
        <NotificationCenter
            variant="ghost"
            side="right"
            align="end"
            class="hover:bg-accent/80 group rounded-md transition-colors" />
        <ThemeSwitcher />
        {#if user}
            <Tooltip>
                {#snippet trigger()}
                    <a href={resolve("auth")} class="cursor-pointer" aria-label="Profile">
                        <Avatar.Root>
                            {#if user.image}
                                <Avatar.Image src={user.image} alt={handle} />
                            {/if}
                            <Avatar.Fallback class="bg-primary text-primary-foreground">
                                {getInitials(handle)}
                            </Avatar.Fallback>
                        </Avatar.Root>
                    </a>
                {/snippet}
                {#snippet content()}
                    <p class="font-medium">
                        {handle}
                    </p>
                {/snippet}
            </Tooltip>

            <Button
                onclick={async () => {
                    await authClient.signOut();
                    await goto(resolve("auth/login"));
                }}
                variant="ghost"
                size="icon"
                class="size-10 cursor-pointer rounded-md"
                aria-label="Logout">
                <LogOut class="size-5" />
            </Button>
        {:else}
            <a href={resolve("auth/login")} class="cursor-pointer" aria-label="Login">
                <Avatar.Root>
                    <Avatar.Fallback class="bg-primary text-primary-foreground">
                        {getInitials("Guest")}
                    </Avatar.Fallback>
                </Avatar.Root>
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
                        <Avatar.Root class="size-8">
                            {#if user.image}
                                <Avatar.Image src={user.image} alt={handle} />
                            {/if}
                            <Avatar.Fallback class="bg-primary text-primary-foreground text-xs">
                                {getInitials(handle)}
                            </Avatar.Fallback>
                        </Avatar.Root>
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
                        <Avatar.Root class="size-8">
                            <Avatar.Fallback class="bg-primary text-primary-foreground text-xs">
                                {getInitials("Guest")}
                            </Avatar.Fallback>
                        </Avatar.Root>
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
                            "hover:bg-accent/80 hover:text-foreground flex w-full items-center gap-3 rounded-xl px-4 py-2.5 text-sm font-medium transition-colors",
                            active ? "bg-accent text-primary" : "text-muted-foreground"
                        ]}
                        aria-current={active ? "page" : undefined}>
                        <item.icon class="size-4" />
                        <span>{item.label}</span>
                    </a>
                {/each}
            </nav>
        </div>
    </div>
{/if}
