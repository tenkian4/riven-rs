<script lang="ts">
    import { setTheme, theme } from "mode-watcher";
    import Palette from "@lucide/svelte/icons/palette";
    import Check from "@lucide/svelte/icons/check";
    import X from "@lucide/svelte/icons/x";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as Popover from "#lib/components/ui/popover/index.js";
    import { cn } from "#lib/utils.js";

    interface Props {
        side?: "top" | "right" | "bottom" | "left";
        align?: "start" | "center" | "end";
        sideOffset?: number;
        class?: string;
        iconClass?: string;
    }

    let {
        side = "right",
        align = "end",
        sideOffset = 10,
        class: className = "",
        iconClass = ""
    }: Props = $props();

    let open = $state(false);

    const themes: Array<{
        key: string;
        name: string;
        swatches: [string, string, string];
    }> = [
        {
            key: "cyberpunk2077",
            name: "Cyberpunk 2077",
            swatches: ["oklch(0.14 0.015 280)", "oklch(0.93 0.195 105)", "oklch(0.84 0.16 196)"]
        },
        {
            key: "amberminimal",
            name: "Amber Minimal",
            swatches: ["oklch(0.2046 0 0)", "oklch(0.7686 0.1647 70.0804)", "oklch(0.4732 0.1247 46.2007)"]
        },
        {
            key: "amethysthaze",
            name: "Amethyst Haze",
            swatches: ["oklch(0.2166 0.0215 292.8474)", "oklch(0.7058 0.0777 302.0489)", "oklch(0.3181 0.0321 308.6149)"]
        },
        {
            key: "bubblegum",
            name: "Bubblegum",
            swatches: ["oklch(0.2497 0.0305 234.1628)", "oklch(0.9195 0.0801 87.667)", "oklch(0.6699 0.0988 356.9762)"]
        },
        {
            key: "caffeine",
            name: "Caffeine",
            swatches: ["oklch(0.1776 0 0)", "oklch(0.9247 0.0524 66.1732)", "oklch(0.285 0 0)"]
        },
        {
            key: "catppuccin",
            name: "Catppuccin",
            swatches: ["oklch(0.188 0.042 285.5)", "oklch(0.779 0.127 301.2)", "oklch(0.849 0.103 331.2)"]
        },
        {
            key: "cyberpunk",
            name: "Cyberpunk",
            swatches: ["oklch(0.1649 0.0352 281.8285)", "oklch(0.6726 0.2904 341.4084)", "oklch(0.8903 0.1739 171.269)"]
        },
        {
            key: "darkmatter",
            name: "Dark Matter",
            swatches: ["oklch(0.1797 0.0043 308.1928)", "oklch(0.7214 0.1337 49.9802)", "oklch(0.3211 0 0)"]
        },
        {
            key: "doom64",
            name: "Doom 64",
            swatches: ["oklch(0.2178 0 0)", "oklch(0.6083 0.209 27.0276)", "oklch(0.7482 0.1235 244.7492)"]
        },
        {
            key: "galacticglitch",
            name: "Galactic Glitch",
            swatches: ["oklch(0.0984 0.0682 264.052)", "oklch(0.968 0.211 109.7692)", "oklch(0.652 0.1901 253.2054)"]
        },
        {
            key: "graphite",
            name: "Graphite",
            swatches: ["oklch(0.2178 0 0)", "oklch(0.7058 0 0)", "oklch(0.3715 0 0)"]
        },
        {
            key: "mochamousse",
            name: "Mocha Mousse",
            swatches: ["oklch(0.2721 0.0141 48.1783)", "oklch(0.7272 0.0539 52.332)", "oklch(0.7473 0.0387 80.5476)"]
        },
        {
            key: "mono",
            name: "Mono",
            swatches: ["oklch(0.1448 0 0)", "oklch(0.5555 0 0)", "oklch(0.3715 0 0)"]
        },
        {
            key: "neobrutalism",
            name: "Neo Brutalism",
            swatches: ["oklch(0 0 0)", "oklch(0.7044 0.1872 23.1858)", "oklch(0.6755 0.1765 252.2592)"]
        },
        {
            key: "solardusk",
            name: "Solar Dusk",
            swatches: ["oklch(0.2161 0.0061 56.0434)", "oklch(0.7049 0.1867 47.6044)", "oklch(0.3598 0.0497 229.3202)"]
        },
        {
            key: "t3-chat",
            name: "T3 Chat",
            swatches: ["oklch(0.2409 0.0201 307.5346)", "oklch(0.4607 0.1853 4.0994)", "oklch(0.3649 0.0508 308.4911)"]
        }
    ];

    const activeThemeName = $derived(
        themes.find((t) => t.key === theme.current)?.name ?? "Cyberpunk 2077"
    );
</script>

<Popover.Root bind:open>
    <Popover.Trigger>
        {#snippet child({ props })}
            <Button
                variant="ghost"
                size="icon"
                aria-label="Change Theme"
                {...props}
                class={cn("cursor-pointer", className)}>
                <Palette class={iconClass} />
            </Button>
        {/snippet}
    </Popover.Trigger>
    <Popover.Content
        {side}
        {align}
        {sideOffset}
        class="border-primary/25 bg-popover/95 text-popover-foreground relative w-[420px] max-w-[calc(100vw-1.5rem)] overflow-hidden rounded-2xl border p-0 shadow-2xl backdrop-blur-2xl">
        <!-- Luminous top hairline -->
        <div
            aria-hidden="true"
            class="via-primary/80 pointer-events-none absolute inset-x-10 top-0 h-px bg-linear-to-r from-transparent to-transparent">
        </div>

        <!-- Header -->
        <div class="border-border/60 flex items-center justify-between gap-2 border-b px-4 py-3.5">
            <div class="flex min-w-0 items-center gap-2.5">
                <h3 class="text-foreground text-base font-bold tracking-tight">Themes</h3>
                <span
                    class="bg-primary/15 text-primary truncate rounded-full px-2.5 py-0.5 font-mono text-[11px] font-semibold">
                    {activeThemeName}
                </span>
            </div>
            <Button
                variant="ghost"
                size="icon"
                aria-label="Close theme picker"
                class="text-muted-foreground hover:text-foreground h-7 w-7 shrink-0"
                onclick={() => (open = false)}>
                <X class="size-4" />
            </Button>
        </div>

        <!-- 2-column swatch grid -->
        <div class="max-h-[min(28rem,calc(100vh-10rem))] overflow-y-auto p-3">
            <div class="grid grid-cols-2 gap-2">
                {#each themes as item (item.key)}
                    {@const active = theme.current === item.key}
                    <button
                        type="button"
                        aria-pressed={active}
                        onclick={() => setTheme(item.key)}
                        class={cn(
                            "group flex items-center justify-between gap-2 rounded-xl border px-3 py-2.5 text-left transition-all duration-150",
                            active
                                ? "border-primary/60 bg-primary/15 text-foreground shadow-[0_0_14px_color-mix(in_oklab,var(--primary)_22%,transparent)]"
                                : "border-border/60 bg-card/50 text-muted-foreground hover:border-primary/40 hover:bg-card hover:text-foreground"
                        )}>
                        <div class="flex min-w-0 items-center gap-2.5">
                            <!-- 3-color palette preview -->
                            <span
                                aria-hidden="true"
                                class="border-border/80 flex h-6 w-11 shrink-0 overflow-hidden rounded-md border shadow-xs">
                                <span class="flex-1" style="background-color: {item.swatches[0]}">
                                </span>
                                <span class="flex-1" style="background-color: {item.swatches[1]}">
                                </span>
                                <span class="flex-1" style="background-color: {item.swatches[2]}">
                                </span>
                            </span>
                            <span class="truncate text-xs font-medium sm:text-sm">
                                {item.name}
                            </span>
                        </div>
                        {#if active}
                            <Check class="text-primary size-4 shrink-0" />
                        {/if}
                    </button>
                {/each}
            </div>
        </div>
    </Popover.Content>
</Popover.Root>
