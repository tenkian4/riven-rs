<script lang="ts">
    import type { Snippet } from "svelte";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Separator } from "#lib/components/ui/separator/index.js";
    import SettingFieldEditor from "./setting-field-editor.svelte";
    import PinStorageCard from "./pin-storage-card.svelte";
    import { buildGeneralSections } from "./helpers";
    import type { SettingsSection } from "./types";

    let {
        section,
        save,
        showSystem = false,
        systemContent
    }: {
        section: SettingsSection;
        save: (section: SettingsSection) => Promise<void>;
        showSystem?: boolean;
        systemContent?: Snippet;
    } = $props();

    let saving = $state(false);
    const groupedSchema = $derived(buildGeneralSections(section.schema ?? []));

    const slugify = (title: string, index: number) =>
        `general-${(title || `section-${index}`).toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;

    const navSections = $derived.by(() => {
        const items = groupedSchema.map((group, i) => ({
            id: slugify(group.title, i),
            title: group.title || "General"
        }));
        if (showSystem && systemContent) {
            items.push({ id: "general-system", title: "System" });
        }
        return items;
    });

    let activeId = $state<string | null>(null);
    const currentId = $derived(activeId ?? navSections[0]?.id ?? null);

    function scrollToSection(id: string) {
        activeId = id;
        const el = document.getElementById(id);
        el?.scrollIntoView({ behavior: "smooth", block: "start" });
    }

    async function onSave() {
        saving = true;
        await save(section);
        saving = false;
    }
</script>

<div class="flex flex-col gap-6 md:flex-row">
    {#if navSections.length > 1}
        <aside class="w-full shrink-0 space-y-2 md:sticky md:top-24 md:w-48 md:self-start">
            <p
                class="text-muted-foreground px-3 pb-0.5 text-xs font-medium tracking-wide uppercase">
                Sections
            </p>
            <nav
                aria-label="General settings sections"
                class="grid grid-cols-2 gap-1 sm:grid-cols-3 md:grid-cols-1">
                {#each navSections as item (item.id)}
                    <button
                        type="button"
                        onclick={() => scrollToSection(item.id)}
                        class="flex w-full items-center rounded-md px-3 py-2 text-left text-sm transition-colors {currentId ===
                        item.id
                            ? 'bg-accent text-accent-foreground font-medium'
                            : 'text-muted-foreground hover:bg-muted hover:text-foreground'}">
                        <span class="truncate">{item.title}</span>
                    </button>
                {/each}
            </nav>
        </aside>

        <Separator class="md:hidden" />
        <Separator orientation="vertical" class="hidden h-auto md:block" />
    {/if}

    <div class="min-w-0 flex-1 space-y-8">
        {#each groupedSchema as group, i (group.title || `__default-${i}`)}
            <section id={slugify(group.title, i)} class="scroll-mt-24 space-y-4">
                {#if group.title}
                    <h2 class="text-lg font-semibold tracking-tight">{group.title}</h2>
                {/if}
                {#each group.fields as field (field.key)}
                    <SettingFieldEditor {field} bind:value={section.values[field.key]} />
                {/each}
                {#if group.title === "Filesystem" && section.values?.filesystem && typeof section.values.filesystem === "object"}
                    <PinStorageCard
                        bind:filesystem={section.values.filesystem as Record<string, unknown>} />
                {/if}
            </section>
        {/each}

        <div class="flex flex-wrap gap-3">
            <Button type="button" disabled={saving} onclick={onSave}>
                {saving ? "Saving…" : "Save general settings"}
            </Button>
        </div>

        {#if showSystem && systemContent}
            <div id="general-system" class="scroll-mt-24 pt-2">
                {@render systemContent()}
            </div>
        {/if}
    </div>
</div>
