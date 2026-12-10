<script lang="ts">
    import { setTheme, theme } from "mode-watcher";
    import Check from "@lucide/svelte/icons/check";
    import Palette from "@lucide/svelte/icons/palette";
    import Play from "@lucide/svelte/icons/play";
    import Sparkles from "@lucide/svelte/icons/sparkles";
    import X from "@lucide/svelte/icons/x";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as Popover from "#lib/components/ui/popover/index.js";
    import * as Select from "#lib/components/ui/select/index.js";
    import { cn } from "#lib/utils.js";

    interface Props {
        side?: "top" | "right" | "bottom" | "left";
        align?: "start" | "center" | "end";
        sideOffset?: number;
        class?: string;
        iconClass?: string;
    }

    interface ThemeMeta {
        key: string;
        name: string;
        bg: string;
        fg: string;
        card: string;
        primary: string;
        primaryFg: string;
        accent: string;
        mutedFg: string;
        border: string;
    }

    let {
        side = "right",
        align = "end",
        sideOffset = 10,
        class: className = "",
        iconClass = ""
    }: Props = $props();

    const themes: ThemeMeta[] = [
        {
            key: "cyberpunk2077",
            name: "Cyberpunk 2077",
            bg: "oklch(0.14 0.015 280)",
            fg: "oklch(0.95 0.01 95)",
            card: "oklch(0.185 0.02 275)",
            primary: "oklch(0.93 0.195 105)",
            primaryFg: "oklch(0.14 0.015 280)",
            accent: "oklch(0.84 0.16 196)",
            mutedFg: "oklch(0.68 0.03 220)",
            border: "oklch(0.3 0.045 215)"
        },
        {
            key: "amberminimal",
            name: "Amber Minimal",
            bg: "oklch(0.2046 0 0)",
            fg: "oklch(0.9219 0 0)",
            card: "oklch(0.2686 0 0)",
            primary: "oklch(0.7686 0.1647 70.0804)",
            primaryFg: "oklch(0 0 0)",
            accent: "oklch(0.4732 0.1247 46.2007)",
            mutedFg: "oklch(0.7155 0 0)",
            border: "oklch(0.3715 0 0)"
        },
        {
            key: "amethysthaze",
            name: "Amethyst Haze",
            bg: "oklch(0.2166 0.0215 292.8474)",
            fg: "oklch(0.9053 0.0245 293.557)",
            card: "oklch(0.2544 0.0301 292.7315)",
            primary: "oklch(0.7058 0.0777 302.0489)",
            primaryFg: "oklch(0.2166 0.0215 292.8474)",
            accent: "oklch(0.3181 0.0321 308.6149)",
            mutedFg: "oklch(0.6974 0.0282 300.0614)",
            border: "oklch(0.3063 0.0359 293.3367)"
        },
        {
            key: "bubblegum",
            name: "Bubblegum",
            bg: "oklch(0.2497 0.0305 234.1628)",
            fg: "oklch(0.9306 0.0197 349.0785)",
            card: "oklch(0.2902 0.0299 233.5352)",
            primary: "oklch(0.9195 0.0801 87.667)",
            primaryFg: "oklch(0.2497 0.0305 234.1628)",
            accent: "oklch(0.6699 0.0988 356.9762)",
            mutedFg: "oklch(0.7794 0.0803 4.133)",
            border: "oklch(0.3907 0.0399 242.2181)"
        },
        {
            key: "caffeine",
            name: "Caffeine",
            bg: "oklch(0.1776 0 0)",
            fg: "oklch(0.9491 0 0)",
            card: "oklch(0.2134 0 0)",
            primary: "oklch(0.9247 0.0524 66.1732)",
            primaryFg: "oklch(0.2029 0.024 200.1962)",
            accent: "oklch(0.285 0 0)",
            mutedFg: "oklch(0.7699 0 0)",
            border: "oklch(0.2351 0.0115 91.7467)"
        },
        {
            key: "catppuccin",
            name: "Catppuccin",
            bg: "oklch(0.188 0.042 285.5)",
            fg: "oklch(0.898 0.024 268.2)",
            card: "oklch(0.165 0.042 284.5)",
            primary: "oklch(0.779 0.127 301.2)",
            primaryFg: "oklch(0.188 0.042 285.5)",
            accent: "oklch(0.849 0.103 331.2)",
            mutedFg: "oklch(0.72 0.035 275.5)",
            border: "oklch(0.552 0.045 275.5)"
        },
        {
            key: "cyberpunk",
            name: "Cyberpunk",
            bg: "oklch(0.1649 0.0352 281.8285)",
            fg: "oklch(0.9513 0.0074 260.7315)",
            card: "oklch(0.2542 0.0611 281.1423)",
            primary: "oklch(0.6726 0.2904 341.4084)",
            primaryFg: "oklch(1 0 0)",
            accent: "oklch(0.8903 0.1739 171.269)",
            mutedFg: "oklch(0.6245 0.05 278.1046)",
            border: "oklch(0.3279 0.0832 280.789)"
        },
        {
            key: "darkmatter",
            name: "Dark Matter",
            bg: "oklch(0.1797 0.0043 308.1928)",
            fg: "oklch(0.8109 0 0)",
            card: "oklch(0.1822 0 0)",
            primary: "oklch(0.7214 0.1337 49.9802)",
            primaryFg: "oklch(0.1797 0.0043 308.1928)",
            accent: "oklch(0.3211 0 0)",
            mutedFg: "oklch(0.6268 0 0)",
            border: "oklch(0.252 0 0)"
        },
        {
            key: "doom64",
            name: "Doom 64",
            bg: "oklch(0.2178 0 0)",
            fg: "oklch(0.9067 0 0)",
            card: "oklch(0.285 0 0)",
            primary: "oklch(0.6083 0.209 27.0276)",
            primaryFg: "oklch(1 0 0)",
            accent: "oklch(0.7482 0.1235 244.7492)",
            mutedFg: "oklch(0.7058 0 0)",
            border: "oklch(0.4091 0 0)"
        },
        {
            key: "galacticglitch",
            name: "Galactic Glitch",
            bg: "oklch(0.0984 0.0682 264.052)",
            fg: "oklch(0.8664 0.2948 142.4953)",
            card: "oklch(0.2284 0.0384 282.9324)",
            primary: "oklch(0.968 0.211 109.7692)",
            primaryFg: "oklch(0 0 0)",
            accent: "oklch(0.652 0.1901 253.2054)",
            mutedFg: "oklch(0.8903 0.2648 136.0072)",
            border: "oklch(0.9054 0.1546 194.7689)"
        },
        {
            key: "graphite",
            name: "Graphite",
            bg: "oklch(0.2178 0 0)",
            fg: "oklch(0.8853 0 0)",
            card: "oklch(0.2435 0 0)",
            primary: "oklch(0.7058 0 0)",
            primaryFg: "oklch(0.2178 0 0)",
            accent: "oklch(0.3715 0 0)",
            mutedFg: "oklch(0.5999 0 0)",
            border: "oklch(0.329 0 0)"
        },
        {
            key: "mochamousse",
            name: "Mocha Mousse",
            bg: "oklch(0.2721 0.0141 48.1783)",
            fg: "oklch(0.9529 0.0146 102.4597)",
            card: "oklch(0.3291 0.0156 50.8936)",
            primary: "oklch(0.7272 0.0539 52.332)",
            primaryFg: "oklch(0.2721 0.0141 48.1783)",
            accent: "oklch(0.7473 0.0387 80.5476)",
            mutedFg: "oklch(0.7575 0.038 50.861)",
            border: "oklch(0.4063 0.0255 40.3627)"
        },
        {
            key: "mono",
            name: "Mono",
            bg: "oklch(0.1448 0 0)",
            fg: "oklch(0.9851 0 0)",
            card: "oklch(0.2134 0 0)",
            primary: "oklch(0.5555 0 0)",
            primaryFg: "oklch(0.9851 0 0)",
            accent: "oklch(0.3715 0 0)",
            mutedFg: "oklch(0.709 0 0)",
            border: "oklch(0.3407 0 0)"
        },
        {
            key: "neobrutalism",
            name: "Neo Brutalism",
            bg: "oklch(0 0 0)",
            fg: "oklch(1 0 0)",
            card: "oklch(0.3211 0 0)",
            primary: "oklch(0.7044 0.1872 23.1858)",
            primaryFg: "oklch(0 0 0)",
            accent: "oklch(0.6755 0.1765 252.2592)",
            mutedFg: "oklch(0.8452 0 0)",
            border: "oklch(1 0 0)"
        },
        {
            key: "solardusk",
            name: "Solar Dusk",
            bg: "oklch(0.2161 0.0061 56.0434)",
            fg: "oklch(0.9699 0.0013 106.4238)",
            card: "oklch(0.2685 0.0063 34.2976)",
            primary: "oklch(0.7049 0.1867 47.6044)",
            primaryFg: "oklch(1 0 0)",
            accent: "oklch(0.3598 0.0497 229.3202)",
            mutedFg: "oklch(0.7161 0.0091 56.259)",
            border: "oklch(0.3741 0.0087 67.5582)"
        },
        {
            key: "t3-chat",
            name: "T3 Chat",
            bg: "oklch(0.2409 0.0201 307.5346)",
            fg: "oklch(0.8398 0.0387 309.5391)",
            card: "oklch(0.2803 0.0232 307.5413)",
            primary: "oklch(0.4607 0.1853 4.0994)",
            primaryFg: "oklch(0.856 0.0618 346.3684)",
            accent: "oklch(0.3649 0.0508 308.4911)",
            mutedFg: "oklch(0.794 0.0372 307.1032)",
            border: "oklch(0.3286 0.0154 343.4461)"
        }
    ];

    let open = $state(false);
    let draftTheme = $state(theme.current ?? "cyberpunk2077");

    $effect(() => {
        if (open) {
            draftTheme = theme.current ?? "cyberpunk2077";
        }
    });

    const preview = $derived(themes.find((t) => t.key === draftTheme) ?? themes[0]);
    const isChanged = $derived(draftTheme !== (theme.current ?? "cyberpunk2077"));

    function applyTheme() {
        setTheme(draftTheme);
        open = false;
    }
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
        class="border-primary/25 bg-popover/95 text-popover-foreground relative w-[440px] max-w-[calc(100vw-1.5rem)] overflow-hidden rounded-2xl border p-0 shadow-2xl backdrop-blur-2xl">
        <!-- Luminous top hairline -->
        <div
            aria-hidden="true"
            class="via-primary/80 pointer-events-none absolute inset-x-10 top-0 h-px bg-linear-to-r from-transparent to-transparent">
        </div>

        <!-- Header -->
        <div class="border-border/60 flex items-center justify-between gap-2 border-b px-5 py-3.5">
            <div class="flex items-center gap-2">
                <Sparkles class="text-primary size-4" />
                <h3 class="text-foreground text-base font-bold tracking-tight">Appearance</h3>
            </div>
            <Button
                variant="ghost"
                size="icon"
                aria-label="Close theme picker"
                class="text-muted-foreground hover:text-foreground h-7 w-7"
                onclick={() => (open = false)}>
                <X class="size-4" />
            </Button>
        </div>

        <div class="space-y-4 p-5">
            <!-- Theme Dropdown -->
            <div class="space-y-1.5">
                <span class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                    Select Theme
                </span>
                <Select.Root type="single" bind:value={draftTheme}>
                    <Select.Trigger
                        aria-label="Select theme"
                        class="border-border bg-background/70 h-10 w-full justify-between">
                        <span class="flex items-center gap-2.5 truncate">
                            <span
                                aria-hidden="true"
                                class="border-border flex h-4.5 w-9 shrink-0 overflow-hidden rounded border">
                                <span class="flex-1" style="background-color: {preview.bg}"></span>
                                <span class="flex-1" style="background-color: {preview.primary}"></span>
                                <span class="flex-1" style="background-color: {preview.accent}"></span>
                            </span>
                            <span class="truncate font-medium">{preview.name}</span>
                        </span>
                    </Select.Trigger>
                    <Select.Content class="max-h-72">
                        {#each themes as item (item.key)}
                            <Select.Item value={item.key} label={item.name}>
                                <span class="flex items-center gap-2.5">
                                    <span
                                        aria-hidden="true"
                                        class="border-border flex h-4 w-8 shrink-0 overflow-hidden rounded border">
                                        <span class="flex-1" style="background-color: {item.bg}"></span>
                                        <span class="flex-1" style="background-color: {item.primary}"></span>
                                        <span class="flex-1" style="background-color: {item.accent}"></span>
                                    </span>
                                    <span>{item.name}</span>
                                </span>
                            </Select.Item>
                        {/each}
                    </Select.Content>
                </Select.Root>
            </div>

            <!-- Palette Swatches -->
            <div class="grid grid-cols-4 gap-2">
                {#each [
                    { label: "Background", color: preview.bg },
                    { label: "Surface", color: preview.card },
                    { label: "Primary", color: preview.primary },
                    { label: "Accent", color: preview.accent }
                ] as swatch (swatch.label)}
                    <div class="border-border/60 bg-background/40 flex flex-col gap-1.5 rounded-lg border p-2">
                        <span
                            aria-hidden="true"
                            class="border-border/60 h-6 w-full rounded-md border"
                            style="background-color: {swatch.color}">
                        </span>
                        <span class="text-muted-foreground text-center font-mono text-[10px]">
                            {swatch.label}
                        </span>
                    </div>
                {/each}
            </div>

            <!-- Live UI Elements Preview -->
            <div class="space-y-1.5">
                <span class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                    Preview
                </span>
                <div
                    class="rounded-xl border p-4 transition-colors duration-200"
                    style="background-color: {preview.bg}; border-color: {preview.border}; color: {preview.fg};">
                    <!-- Mock Card inside Preview -->
                    <div
                        class="space-y-3 rounded-lg border p-3.5"
                        style="background-color: {preview.card}; border-color: {preview.border};">
                        <div class="flex items-center justify-between gap-2">
                            <div class="flex items-center gap-2">
                                <span
                                    class="h-4 w-1 rounded-full"
                                    style="background-color: {preview.primary};">
                                </span>
                                <span class="text-sm font-bold tracking-tight">Blade Runner 2049</span>
                            </div>
                            <span
                                class="rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold"
                                style="background-color: color-mix(in oklab, {preview.primary} 18%, transparent); color: {preview.primary};">
                                Completed
                            </span>
                        </div>

                        <p class="text-xs leading-relaxed" style="color: {preview.mutedFg};">
                            4K HDR · Dolby Atmos · Ready to stream from your library.
                        </p>

                        <!-- Mock Progress Bar -->
                        <div
                            class="h-1.5 w-full overflow-hidden rounded-full"
                            style="background-color: {preview.bg};">
                            <div
                                class="h-full w-3/4 rounded-full"
                                style="background-color: {preview.primary};">
                            </div>
                        </div>

                        <!-- Mock Buttons -->
                        <div class="flex items-center gap-2 pt-0.5">
                            <span
                                class="inline-flex h-7 items-center gap-1.5 rounded-md px-3 text-xs font-semibold"
                                style="background-color: {preview.primary}; color: {preview.primaryFg};">
                                <Play class="size-3 fill-current" />
                                Play Now
                            </span>
                            <span
                                class="inline-flex h-7 items-center rounded-md border px-2.5 text-xs font-medium"
                                style="border-color: {preview.border}; color: {preview.fg};">
                                Manage
                            </span>
                            <span
                                class="ml-auto rounded-md px-2 py-0.5 font-mono text-[10px]"
                                style="background-color: color-mix(in oklab, {preview.accent} 25%, transparent); color: {preview.fg};">
                                2160p
                            </span>
                        </div>
                    </div>
                </div>
            </div>
        </div>

        <!-- Footer with Cancel & Apply -->
        <div class="border-border/60 bg-muted/20 flex items-center justify-end gap-2 border-t px-5 py-3">
            <Button variant="ghost" size="sm" onclick={() => (open = false)}>
                Cancel
            </Button>
            <Button size="sm" class="gap-1.5" disabled={!isChanged} onclick={applyTheme}>
                <Check class="size-3.5" />
                {isChanged ? "Apply Theme" : "Applied"}
            </Button>
        </div>
    </Popover.Content>
</Popover.Root>
