<script lang="ts">
    import "../app.css";
    // Every font the app uses is imported here, once. The per-weight files are
    // deliberate: the `latin.css` barrels pull every weight a family ships (8
    // for JetBrains Mono, 7 for Merriweather), and we use four and two. Adding
    // a `font-light`/`font-black` utility means adding the matching weight
    // here, or the browser synthesises it.
    // Oxanium is the UI font, so it keeps latin-ext — media titles are full of
    // Polish/Czech/Turkish characters that plain latin does not cover.
    import "@fontsource/oxanium/latin-400.css";
    import "@fontsource/oxanium/latin-500.css";
    import "@fontsource/oxanium/latin-600.css";
    import "@fontsource/oxanium/latin-700.css";
    import "@fontsource/oxanium/latin-ext-400.css";
    import "@fontsource/oxanium/latin-ext-500.css";
    import "@fontsource/oxanium/latin-ext-600.css";
    import "@fontsource/oxanium/latin-ext-700.css";
    import "@fontsource/jetbrains-mono/latin-400.css";
    import "@fontsource/jetbrains-mono/latin-500.css";
    import "@fontsource/jetbrains-mono/latin-600.css";
    import "@fontsource/jetbrains-mono/latin-700.css";
    import "@fontsource/merriweather/latin-400.css";
    import "@fontsource/merriweather/latin-500.css";
    import { navigating } from "$app/state";
    import { ModeWatcher, setTheme, theme } from "mode-watcher";
    import { onMount, type Snippet } from "svelte";
    import { authClient } from "#lib/auth-client.js";
    import {
        sanitizeCustomTheme,
        saveCustomThemes,
        syncCustomThemeStylesheet,
        type CustomTheme
    } from "#lib/utils/custom-themes.js";

    let { children }: { children: Snippet } = $props();

    onMount(() => {
        syncCustomThemeStylesheet();

        // Sync per-user custom themes & active theme from Postgres when signed in.
        void authClient.appearance.get().then(({ data }) => {
            if (!data) return;
            const remoteThemes = (data.custom_themes ?? [])
                .map((item) => sanitizeCustomTheme(item))
                .filter((t): t is CustomTheme => t !== null);
            if (remoteThemes.length > 0) {
                saveCustomThemes(remoteThemes);
            }
            if (data.active_theme && data.active_theme !== theme.current) {
                setTheme(data.active_theme);
            }
        });
    });
</script>

<ModeWatcher defaultMode="dark" defaultTheme="cyberpunk2077" />
{#if navigating.to}
    <div class="bg-primary pointer-events-none fixed top-0 left-0 z-50 h-0.5 w-full animate-pulse"></div>
{/if}
{@render children()}
