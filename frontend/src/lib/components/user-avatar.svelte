<script lang="ts">
    import * as Avatar from "#lib/components/ui/avatar/index.js";
    import { cn, getInitials } from "#lib/utils.js";

    type Size = "sm" | "md" | "lg";

    interface Props {
        name: string;
        image?: string | null;
        size?: Size;
        class?: string;
    }

    const SIZE_CLASSES: Record<Size, { root: string; text: string }> = {
        sm: { root: "size-8", text: "text-sm" },
        md: { root: "size-9", text: "text-base" },
        lg: { root: "size-18", text: "text-2xl" }
    };

    // Deterministic angular facet layouts (4 variants, further rotated by user hash).
    const FACET_VARIANTS = [
        [
            { points: "0,0 62,0 38,48 0,34", tone: "p-hi" },
            { points: "62,0 100,0 100,56 38,48", tone: "c-hi" },
            { points: "0,34 38,48 28,100 0,100", tone: "c-lo" },
            { points: "38,48 100,56 100,100 28,100", tone: "p-lo" }
        ],
        [
            { points: "0,0 45,0 58,42 0,55", tone: "c-hi" },
            { points: "45,0 100,0 100,38 58,42", tone: "p-hi" },
            { points: "0,55 58,42 72,100 0,100", tone: "p-lo" },
            { points: "58,42 100,38 100,100 72,100", tone: "c-lo" }
        ],
        [
            { points: "0,0 100,0 64,46 18,36", tone: "p-hi" },
            { points: "0,0 18,36 44,100 0,100", tone: "c-hi" },
            { points: "18,36 64,46 100,100 44,100", tone: "p-lo" },
            { points: "100,0 100,100 64,46", tone: "c-lo" }
        ],
        [
            { points: "0,0 54,0 24,58 0,44", tone: "c-lo" },
            { points: "54,0 100,0 100,64 66,46", tone: "p-hi" },
            { points: "24,58 66,46 100,64 100,100 46,100", tone: "c-hi" },
            { points: "0,44 24,58 46,100 0,100", tone: "p-lo" }
        ]
    ] as const;

    const TONE_FILL: Record<string, string> = {
        "p-hi": "color-mix(in oklab, var(--primary) 34%, var(--card))",
        "p-lo": "color-mix(in oklab, var(--primary) 16%, var(--background))",
        "c-hi": "color-mix(in oklab, var(--chart-2) 30%, var(--card))",
        "c-lo": "color-mix(in oklab, var(--chart-2) 14%, var(--background))"
    };

    let { name, image = null, size = "md", class: className = "" }: Props = $props();

    function hashName(value: string): number {
        let h = 2166136261;
        for (let i = 0; i < value.length; i++) {
            h ^= value.charCodeAt(i);
            h = Math.imul(h, 16777619);
        }
        return h >>> 0;
    }

    const hash = $derived(hashName(name.trim().toLowerCase() || "guest"));
    const facets = $derived(FACET_VARIANTS[hash % FACET_VARIANTS.length]);
    const rotation = $derived(((hash >> 3) % 4) * 90);
    const initials = $derived(getInitials(name));
</script>

<Avatar.Root
    class={cn(
        SIZE_CLASSES[size].root,
        "ring-1 ring-[color-mix(in_oklab,var(--chart-2)_50%,var(--border))]",
        className
    )}>
    {#if image}
        <Avatar.Image src={image} alt={name} />
    {/if}
    <Avatar.Fallback class="bg-card relative overflow-hidden p-0">
        <svg
            viewBox="0 0 100 100"
            preserveAspectRatio="none"
            aria-hidden="true"
            class="pointer-events-none absolute inset-0 size-full">
            <g transform="rotate({rotation} 50 50)">
                {#each facets as facet, idx (idx)}
                    <polygon
                        points={facet.points}
                        fill={TONE_FILL[facet.tone]}
                        stroke="color-mix(in oklab, var(--foreground) 10%, transparent)"
                        stroke-width="1" />
                {/each}
            </g>
        </svg>
        <span
            class={cn(
                "text-foreground relative z-10 font-bold tracking-tight uppercase drop-shadow-[0_1px_2px_rgba(0,0,0,0.85)]",
                SIZE_CLASSES[size].text
            )}>
            {initials}
        </span>
    </Avatar.Fallback>
</Avatar.Root>
