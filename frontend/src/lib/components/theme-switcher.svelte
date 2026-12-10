<script lang="ts">
    import { setTheme, theme } from "mode-watcher";
    import Pallete from "@lucide/svelte/icons/palette";
    import Check from "@lucide/svelte/icons/check";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";

    import { cn } from "#lib/utils.js";

    interface Props {
        side?: "top" | "right" | "bottom" | "left";
        align?: "start" | "center" | "end";
        class?: string;
        iconClass?: string;
    }

    let { side = "right", align = "end", class: className = "", iconClass = "" }: Props = $props();

    const themes = {
        amberminimal: "Amber Minimal",
        amethysthaze: "Amethyst Haze",
        bubblegum: "Bubblegum",
        caffeine: "Caffeine",
        catppuccin: "Catppuccin",
        cyberpunk: "Cyberpunk",
        cyberpunk2077: "Cyberpunk 2077",
        darkmatter: "Dark Matter",
        doom64: "Doom 64",
        galacticglitch: "Galactic Glitch",
        graphite: "Graphite",
        mochamousse: "Mocha Mousse",
        mono: "Mono",
        neobrutalism: "Neo Brutalism",
        solardusk: "Solar Dusk",
        "t3-chat": "T3 Chat"
    };
</script>

<DropdownMenu.Root>
    <DropdownMenu.Trigger>
        {#snippet child({ props })}
            <Button
                variant="ghost"
                size="icon"
                aria-label="Change Theme"
                {...props}
                class={cn("cursor-pointer", className)}>
                <Pallete class={iconClass} />
            </Button>
        {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.Content
        {side}
        {align}
        class="border-border bg-popover/95 text-popover-foreground max-h-72 overflow-y-auto rounded-2xl border shadow-2xl backdrop-blur-2xl">
        <DropdownMenu.Group class="space-y-1 p-2">
            <DropdownMenu.Label>Theme</DropdownMenu.Label>
            <DropdownMenu.Separator />
            {#each Object.entries(themes) as [key, name] (key)}
                <DropdownMenu.Item
                    class="flex items-center justify-between {theme.current === key
                        ? 'bg-accent/80 hover:bg-accent/90'
                        : 'hover:bg-accent/80'}"
                    onclick={() => {
                        setTheme(key);
                    }}>
                    <span>{name}</span>
                    {#if theme.current === key}
                        <Check class="ml-2 size-4" />
                    {/if}
                </DropdownMenu.Item>
            {/each}
        </DropdownMenu.Group>
    </DropdownMenu.Content>
</DropdownMenu.Root>
