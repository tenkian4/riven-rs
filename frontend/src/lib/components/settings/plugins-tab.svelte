<script lang="ts">
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Separator } from "#lib/components/ui/separator/index.js";
    import SettingFieldEditor from "./setting-field-editor.svelte";
    import NotificationTemplateBuilder from "./notification-template-builder.svelte";
    import NotificationEndpointsEditor from "./notification-endpoints-editor.svelte";
    import { groupPluginsByCategory, pluginStatus, buildGeneralSections } from "./helpers";
    import { gqlClient } from "#lib/graphql-client.js";
    import { SEND_TEST_NOTIFICATION } from "./operations";
    import { toast } from "svelte-sonner";
    import type { SettingsSection, SetupGroup } from "./types";

    let {
        sections,
        groups,
        save
    }: {
        sections: SettingsSection[];
        groups: SetupGroup[];
        save: (section: SettingsSection) => Promise<void>;
    } = $props();

    let selectedId = $state<string | null>(null);
    let saving = $state(false);
    const selected = $derived(sections.find((s) => s.id === selectedId) ?? sections[0] ?? null);
    const groupedSchema = $derived(buildGeneralSections(selected?.schema ?? []));

    // The notifications plugin's movie/show template sections each get an
    // inline "send a test notification" action so a template can be
    // previewed without waiting for a real download. Keyed by section title
    // rather than a boolean per category, since a plugin could in principle
    // have more than two testable sections later.
    const TESTABLE_NOTIFICATION_SECTIONS: Record<string, "MOVIE" | "EPISODE"> = {
        "Movie notifications": "MOVIE",
        "TV show notifications": "EPISODE"
    };
    const NOTIFICATION_TEMPLATE_KEYS: Record<
        string,
        { kind: "MOVIE" | "EPISODE"; toggle: string; title: string; body: string }
    > = {
        "Movie notifications": {
            kind: "MOVIE",
            toggle: "movie_use_custom_template",
            title: "movie_title_template",
            body: "movie_body_template"
        },
        "TV show notifications": {
            kind: "EPISODE",
            toggle: "show_use_custom_template",
            title: "show_title_template",
            body: "show_body_template"
        }
    };
    let testing = $state<Record<string, boolean>>({});

    // Saves the plugin's current draft values before dispatching the test —
    // otherwise a template edited but not yet saved would test against the
    // stale, previously-persisted template instead of what's on screen,
    // silently misleading whoever is trying to verify their edit.
    async function sendTestNotification(sectionTitle: string) {
        const itemType = TESTABLE_NOTIFICATION_SECTIONS[sectionTitle];
        if (!itemType || testing[sectionTitle] || saving || !selected) return;
        testing[sectionTitle] = true;
        try {
            await save(selected);
            await gqlClient<{ sendTestNotification: boolean }>(SEND_TEST_NOTIFICATION, {
                itemType
            });
            toast.success(`Test ${itemType === "MOVIE" ? "movie" : "show"} notification sent`);
        } catch (error) {
            toast.error(
                error instanceof Error ? error.message : "Failed to send test notification"
            );
        } finally {
            testing[sectionTitle] = false;
        }
    }

    const grouped = $derived(groupPluginsByCategory(sections, groups));

    async function savePlugin() {
        if (!selected) return;
        saving = true;
        await save(selected);
        saving = false;
    }
</script>

{#if sections.length === 0}
    <p class="text-muted-foreground text-sm">No plugins registered.</p>
{:else}
    <div class="flex flex-col gap-6 md:flex-row">
        <aside class="w-full shrink-0 space-y-4 md:w-48">
            {#each grouped as group (group.title)}
                <div class="space-y-1">
                    <p
                        class="text-muted-foreground px-3 pb-0.5 text-xs font-medium tracking-wide uppercase">
                        {group.title}
                    </p>
                    <div class="grid grid-cols-2 gap-1 sm:grid-cols-3 md:grid-cols-1">
                        {#each group.sections as section (section.id)}
                            <button
                                type="button"
                                onclick={() => (selectedId = section.id)}
                                class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left text-sm transition-colors {selected?.id ===
                                section.id
                                    ? 'bg-accent text-accent-foreground'
                                    : 'hover:bg-muted'}">
                                <span
                                    class="h-2 w-2 shrink-0 rounded-full {section.enabled
                                        ? section.valid
                                            ? 'bg-green-500'
                                            : 'bg-amber-500'
                                        : 'bg-zinc-500'}">
                                </span>
                                <span class="truncate">{section.title}</span>
                            </button>
                        {/each}
                    </div>
                </div>
            {/each}
        </aside>

        <Separator class="md:hidden" />
        <Separator orientation="vertical" class="hidden h-auto md:block" />

        <div class="min-w-0 flex-1">
            {#if selected}
				<div class="mb-4 flex items-center gap-3">
					<h2 class="text-lg font-medium">{selected.title}</h2>
					<Badge variant={pluginStatus(selected).variant}>{pluginStatus(selected).label}</Badge>
                    {#if selected.version}
                        <span class="text-muted-foreground text-xs">v{selected.version}</span>
                    {/if}
                </div>

                <div class="space-y-8">
                    {#each groupedSchema as group, i (group.title || `__default-${i}`)}
                        <section class="space-y-4">
                            {#if group.title}
                                <h3 class="text-base font-semibold tracking-tight">{group.title}</h3>
                            {/if}
                            {#if group.title in NOTIFICATION_TEMPLATE_KEYS}
                                {@const cfg = NOTIFICATION_TEMPLATE_KEYS[group.title]}
                                <NotificationTemplateBuilder
                                    kind={cfg.kind}
                                    bind:useCustom={
                                        () => Boolean(selected.values[cfg.toggle]),
                                        (v) => {
                                            selected.values[cfg.toggle] = v;
                                        }
                                    }
                                    bind:titleTemplate={
                                        () => String(selected.values[cfg.title] ?? ""),
                                        (v) => {
                                            selected.values[cfg.title] = v;
                                        }
                                    }
                                    bind:bodyTemplate={
                                        () => String(selected.values[cfg.body] ?? ""),
                                        (v) => {
                                            selected.values[cfg.body] = v;
                                        }
                                    } />
                            {:else}
                                {#each group.fields as field (field.key)}
                                    {#if selected.id === "notifications" && field.key === "urls"}
                                        <NotificationEndpointsEditor
                                            lockedByEnv={field.locked_by_env}
                                            bind:value={
                                                () => String(selected.values[field.key] ?? ""),
                                                (v) => {
                                                    selected.values[field.key] = v;
                                                }
                                            } />
                                    {:else}
                                        <SettingFieldEditor
                                            {field}
                                            bind:value={selected.values[field.key]} />
                                    {/if}
                                {/each}
                            {/if}
                            {#if group.title in TESTABLE_NOTIFICATION_SECTIONS}
                                <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
                                    disabled={testing[group.title] || saving}
                                    onclick={() => sendTestNotification(group.title)}>
                                    {testing[group.title] ? "Sending…" : "Send test notification"}
                                </Button>
                            {/if}
                        </section>
                    {/each}
                </div>

                <div class="mt-6">
                    <Button type="button" disabled={saving} onclick={savePlugin}>
                        {saving ? "Saving…" : "Save plugin settings"}
                    </Button>
                </div>
            {/if}
        </div>
    </div>
{/if}
