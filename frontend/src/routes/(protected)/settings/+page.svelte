<script lang="ts">
    import { can } from "#lib/permissions.js";
    import { toast } from "svelte-sonner";
    import { gqlClient } from "#lib/graphql-client.js";
    import PageShell from "#lib/components/page-shell.svelte";
    import * as Tabs from "#lib/components/ui/tabs/index.js";
    import GeneralTab from "#lib/components/settings/general-tab.svelte";
    import PluginsTab from "#lib/components/settings/plugins-tab.svelte";
    import RankingTab from "#lib/components/settings/ranking-tab.svelte";
    import SystemTab from "#lib/components/settings/system-tab.svelte";
    import UserManagement from "#lib/components/auth/user-management.svelte";
    import { page } from "$app/state";
    import type { PageData } from "./$types";
    import type {
        CustomProfile,
        QualityProfile,
        SettingsSection
    } from "#lib/components/settings/types.js";
    import {
        UPDATE_SETTINGS,
        SAVE_CUSTOM_PROFILE,
        DELETE_CUSTOM_PROFILE,
        SET_PROFILE_ENABLED,
        UPDATE_PROFILE_SETTINGS,
        UPDATE_DEFAULT_RANK_SETTINGS,
        CUSTOM_PROFILES
    } from "#lib/components/settings/operations.js";
    import { untrack } from "svelte";

    let { data }: { data: PageData } = $props();

    const canManageSettings = $derived(can(page.data.permissions, "MANAGE_SETTINGS"));

    let activeTab = $state("general");

    // Settings sections (general + plugins) — the unified, typed surface.
    let sections = $state<SettingsSection[]>(
        untrack(() => (data.sections ?? []).map((s) => ({ ...s, values: { ...s.values } })))
    );
    const generalSection = $derived(sections.find((s) => s.kind === "general") ?? null);
    const pluginSections = $derived(sections.filter((s) => s.kind === "plugin"));

    // Single write path for the general section and every plugin.
    async function saveSection(section: SettingsSection) {
        try {
            const result = await gqlClient<{ updateSettings: SettingsSection }>(UPDATE_SETTINGS, {
                section: section.id,
                values: section.values
            });
            const updated = result.updateSettings;
            const index = sections.findIndex((s) => s.id === updated.id);
            if (index >= 0) sections[index] = updated;
            toast.success(
                section.kind === "general" ? "General settings saved" : "Plugin settings saved"
            );
        } catch (error) {
            toast.error(error instanceof Error ? error.message : "Failed to save settings");
        }
    }

    // Ranking is a distinct domain (presets + custom profiles), kept separate.
    let rank = $state<Record<string, unknown>>(
        untrack(() => JSON.parse(JSON.stringify(data.rankSettings ?? {})))
    );
    let globalRankSettings = $state<Record<string, unknown>>(
        untrack(() => JSON.parse(JSON.stringify(data.globalRankSettings ?? {})))
    );
    const qualityProfiles: QualityProfile[] = untrack(() => data.qualityProfiles ?? []);
    let customProfiles = $state<CustomProfile[]>(untrack(() => data.customProfiles ?? []));
    let activeProfileName = $state<string | null>(untrack(() => data.initialProfileName ?? null));
    let newProfileName = $state("");
    let savingProfile = $state(false);

    function applyProfile(settings: Record<string, unknown>, profileName?: string) {
        activeProfileName = profileName ?? null;
        rank = JSON.parse(JSON.stringify(settings)) as Record<string, unknown>;
    }

    function editDefaultProfile() {
        applyProfile(globalRankSettings, undefined);
    }

    async function saveActiveProfileSettings() {
        const settings = JSON.parse(JSON.stringify(rank)) as Record<string, unknown>;
        if (!activeProfileName) {
            try {
                await gqlClient<{ updateDefaultRankSettings: unknown }>(
                    UPDATE_DEFAULT_RANK_SETTINGS,
                    { settings: rank }
                );
                globalRankSettings = settings;
                return;
            } catch {
                throw new Error("Failed to update Global / Default ranking settings");
            }
        }
        try {
            await gqlClient<{ updateProfileSettings: unknown }>(UPDATE_PROFILE_SETTINGS, {
                name: activeProfileName,
                settings: rank
            });

            const customProfile = customProfiles.find(
                (profile) => profile.name === activeProfileName
            );
            if (customProfile) customProfile.settings = settings;
            const qualityProfile = qualityProfiles.find(
                (profile) => profile.id === activeProfileName
            );
            if (qualityProfile) qualityProfile.settings = settings;
        } catch {
            throw new Error("Failed to update active ranking profile");
        }
    }

    async function saveAsProfile() {
        const name = newProfileName.trim();
        if (!name) return;
        savingProfile = true;
        try {
            const result = await gqlClient<{ saveCustomProfile: CustomProfile }>(
                SAVE_CUSTOM_PROFILE,
                { id: null, name, settings: rank }
            );
            const profile = result.saveCustomProfile;
            const idx = customProfiles.findIndex((p) => p.id === profile.id);
            if (idx >= 0) customProfiles[idx] = profile;
            else customProfiles.push(profile);
            newProfileName = "";
            toast.success(`Profile "${profile.name}" saved`);
        } catch {
            toast.error("Failed to save profile");
        } finally {
            savingProfile = false;
        }
    }

    async function toggleProfileEnabled(name: string, enabled: boolean) {
        try {
            if (enabled) {
                const others = customProfiles.filter((p) => p.enabled && p.name !== name);
                await Promise.all(
                    others.map((p) =>
                        gqlClient<{ setProfileEnabled: unknown }>(SET_PROFILE_ENABLED, {
                            name: p.name,
                            enabled: false
                        })
                    )
                );
            }
            await gqlClient<{ setProfileEnabled: unknown }>(SET_PROFILE_ENABLED, { name, enabled });
            const data = await gqlClient<{ customProfiles: CustomProfile[] }>(CUSTOM_PROFILES);
            customProfiles = data.customProfiles ?? customProfiles;
            const anyEnabled = customProfiles.some((p) => p.enabled);
            if (enabled) {
                toast.success(`Profile "${name}" enabled`);
            } else if (!anyEnabled) {
                toast.success("No profile enabled — using Global / Default");
            } else {
                toast.success(`Profile "${name}" disabled`);
            }
        } catch {
            toast.error("Failed to update profile");
        }
    }

    async function deleteCustomProfile(id: number, name: string) {
        try {
            await gqlClient<{ deleteCustomProfile: unknown }>(DELETE_CUSTOM_PROFILE, { id });
            customProfiles = customProfiles.filter((p) => p.id !== id);
            toast.success(`Profile "${name}" deleted`);
        } catch {
            toast.error("Failed to delete profile");
        }
    }
</script>

<svelte:head>
    <title>Settings - Riven</title>
</svelte:head>

<PageShell width="narrow">
    <div class="w-full">
        <header class="border-border/60 mb-6 border-b pb-5">
            <h1 class="text-3xl font-bold tracking-tight">Settings</h1>
            <p class="text-muted-foreground mt-1 text-sm">
                Configure Riven, plugins, ranking preferences, and users.
            </p>
        </header>

        <Tabs.Root bind:value={activeTab}>
            <Tabs.List class="mb-6 w-full justify-start">
                <Tabs.Trigger value="general">General</Tabs.Trigger>
                <Tabs.Trigger value="plugins">Plugins</Tabs.Trigger>
                <Tabs.Trigger value="ranking">Ranking</Tabs.Trigger>
                {#if data.isAdmin}
                    <Tabs.Trigger value="users">Users</Tabs.Trigger>
                {/if}
            </Tabs.List>

            <Tabs.Content value="general">
                {#if generalSection}
                    <GeneralTab
                        section={generalSection}
                        save={saveSection}
                        showSystem={canManageSettings}>
                        {#snippet systemContent()}
                            <SystemTab />
                        {/snippet}
                    </GeneralTab>
                {:else if canManageSettings}
                    <SystemTab />
                {/if}
            </Tabs.Content>

            <Tabs.Content value="plugins">
                <PluginsTab
                    sections={pluginSections}
                    groups={data.setupGroups}
                    save={saveSection} />
            </Tabs.Content>

            <Tabs.Content value="ranking">
                <RankingTab
                    bind:rank
                    rankSchema={data.rankSettingsSchema}
                    {qualityProfiles}
                    bind:customProfiles
                    bind:activeProfileName
                    bind:newProfileName
                    bind:savingProfile
                    {saveAsProfile}
                    {toggleProfileEnabled}
                    {applyProfile}
                    {editDefaultProfile}
                    {deleteCustomProfile}
                    {saveActiveProfileSettings} />
            </Tabs.Content>
            {#if data.isAdmin}
                <Tabs.Content value="users">
                    <UserManagement
                        users={data.managedUsers}
                        currentUserId={data.currentUserId} />
                </Tabs.Content>
            {/if}
        </Tabs.Root>
    </div>
</PageShell>
