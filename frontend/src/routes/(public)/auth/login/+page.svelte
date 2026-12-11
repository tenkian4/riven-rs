<script lang="ts">
    import { onMount } from "svelte";
    import { goto } from "$app/navigation";
    import { resolve } from "$app/paths";
    import Check from "@lucide/svelte/icons/check";
    import Eye from "@lucide/svelte/icons/eye";
    import EyeOff from "@lucide/svelte/icons/eye-off";
    import Fingerprint from "@lucide/svelte/icons/fingerprint";
    import KeyRound from "@lucide/svelte/icons/key-round";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import Mountain from "@lucide/svelte/icons/mountain";
    import { toast } from "svelte-sonner";

    import { authClient, type OidcProviderSummary } from "#lib/auth-client.js";
    import { createScopedLogger } from "#lib/logger.js";
    import {
        browserSupportsPasskeys,
        supportsConditionalMediation,
        PasskeyCancelledError
    } from "#lib/passkeys.js";
    import { cn } from "#lib/utils.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import { Label } from "#lib/components/ui/label/index.js";
    import * as Tabs from "#lib/components/ui/tabs/index.js";
    import ThemeSwitcher from "#lib/components/theme-switcher.svelte";

    const logger = createScopedLogger("login");

    let username = $state("");
    let password = $state("");
    let showPassword = $state(false);
    let submitting = $state(false);
    let enteringApp = $state(false);
    let errorMessage = $state<string | null>(null);
    let returningVisitor = $state(false);

    const RETURNING_KEY = "riven:returning";

    function detectReturningVisitor(): boolean {
        if (typeof window === "undefined") return false;
        if (document.cookie.trim().length > 0) return true;
        try {
            if (window.localStorage.getItem(RETURNING_KEY) === "1") return true;
            for (let i = 0; i < window.localStorage.length; i++) {
                const key = window.localStorage.key(i);
                if (key && !key.startsWith("mode-watcher-")) {
                    return true;
                }
            }
        } catch {
            // Storage unavailable (e.g. strict privacy mode) — treat as fresh visit.
        }
        return false;
    }

    const greeting = $derived(returningVisitor ? "Welcome Back" : "Welcome");

    // Sign-up is offered only while the instance has no accounts; the first one
    // becomes the admin. The backend enforces this — this flag just decides
    // whether to render the tab.
    let signUpAvailable = $state(false);
    let passwordLoginEnabled = $state(false);
    let authStatusLoaded = $state(false);
    let activeTab = $state("login");
    let signUpUsername = $state("");
    let signUpEmail = $state("");
    let signUpPassword = $state("");
    let signUpConfirm = $state("");

    let passkeysAvailable = $state(false);
    let passkeyBusy = $state(false);
    let plexBusy = $state(false);
    let oidcProviders = $state<OidcProviderSummary[]>([]);
    let oidcBusyId = $state<string | null>(null);

    // Only one `credentials.get()` may be outstanding, so the autofill request
    // has to be cancelled before the button opens a modal one.
    let autofillAbort: AbortController | null = null;

    async function finishSignIn() {
        try {
            window.localStorage.setItem(RETURNING_KEY, "1");
        } catch {
            // Ignore storage errors in restricted contexts.
        }
        const reducedMotion =
            typeof window !== "undefined" &&
            window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        if (!reducedMotion) {
            enteringApp = true;
            await new Promise((r) => setTimeout(r, 420));
        }
        return goto(resolve(""), { refreshAll: true });
    }

    async function signIn(event: SubmitEvent) {
        event.preventDefault();
        submitting = true;
        errorMessage = null;

        const { error } = await authClient.signIn.username({ username, password });

        submitting = false;
        if (error) {
            // Not distinguishing "no such user" from "wrong password": that
            // difference is a user-enumeration oracle.
            errorMessage = error.message ?? "Sign in failed";
            return;
        }
        await finishSignIn();
    }

    async function signUp(event: SubmitEvent) {
        event.preventDefault();
        errorMessage = null;

        if (signUpPassword !== signUpConfirm) {
            errorMessage = "Passwords do not match.";
            return;
        }

        submitting = true;
        const { error } = await authClient.signUp.email({
            username: signUpUsername,
            email: signUpEmail,
            password: signUpPassword
        });
        submitting = false;

        if (error) {
            errorMessage = error.message;
            return;
        }
        toast.success("Admin account created.");
        await finishSignIn();
    }

    onMount(() => {
        returningVisitor = detectReturningVisitor();
        passkeysAvailable = browserSupportsPasskeys();

        void authClient.firstUserAvailable().then(({ data }) => {
            signUpAvailable = data?.available === true;
            passwordLoginEnabled = data?.password_login_enabled !== false;
            authStatusLoaded = true;
            if (signUpAvailable) activeTab = "signup";
        });

        void authClient.oidcProviders().then(({ data }) => {
            oidcProviders = data ?? [];
        });

        if (!passkeysAvailable) return;

        // Conditional mediation offers passkeys from inside the username field.
        // Failures stay in the log: the user did not ask for this, and the form
        // behind it still works.
        let cancelled = false;
        void (async () => {
            if (!(await supportsConditionalMediation()) || cancelled) return;
            autofillAbort = new AbortController();
            try {
                const { error } = await authClient.signIn.passkey({
                    conditional: true,
                    signal: autofillAbort.signal
                });
                if (error) {
                    logger.debug("passkey autofill rejected", error.message);
                    return;
                }
                await finishSignIn();
            } catch (error) {
                if (!(error instanceof PasskeyCancelledError)) {
                    logger.debug("passkey autofill failed", error);
                }
            }
        })();

        return () => {
            cancelled = true;
            autofillAbort?.abort();
        };
    });

    async function signInWithPasskey() {
        autofillAbort?.abort();
        autofillAbort = null;

        passkeyBusy = true;
        errorMessage = null;
        try {
            const { error } = await authClient.signIn.passkey();
            if (error) {
                errorMessage = error.message;
                return;
            }
            await finishSignIn();
        } catch (error) {
            if (!(error instanceof PasskeyCancelledError)) {
                errorMessage = "Passkey authentication failed";
                logger.error("passkey sign-in failed", error);
            }
        } finally {
            passkeyBusy = false;
        }
    }

    async function signInWithPlex() {
        plexBusy = true;
        errorMessage = null;

        // Opened before the await: a popup opened afterwards is blocked, because
        // by then the click is no longer what caused it.
        const plexTab = window.open("", "_blank");
        const { data, error } = await authClient.plex.start();
        if (error || !data) {
            plexTab?.close();
            plexBusy = false;
            errorMessage = error?.message ?? "Could not start Plex sign-in";
            return;
        }

        if (!plexTab) {
            plexBusy = false;
            toast.info("Allow pop-ups to sign in with Plex, then try again.");
            return;
        }
        plexTab.location.href = data.auth_url;

        // Plex PINs live for 15 minutes; give up well before that so a forgotten
        // tab does not poll forever.
        const deadline = Date.now() + 3 * 60 * 1000;
        while (Date.now() < deadline) {
            await new Promise((r) => setTimeout(r, 2000));
            const { data: status, error: pollError } = await authClient.plex.poll(data.handle);
            if (pollError) {
                plexBusy = false;
                errorMessage = pollError.message;
                return;
            }
            if (status && !status.pending) {
                plexTab.close();
                plexBusy = false;
                await finishSignIn();
                return;
            }
        }

        plexBusy = false;
        errorMessage = "Plex sign-in timed out";
    }

    async function signInWithOidc(id: string) {
        oidcBusyId = id;
        errorMessage = null;

        const { data, error } = await authClient.signIn.social({
            provider: id,
            callback_url: window.location.origin + resolve("")
        });
        if (error || !data?.url) {
            oidcBusyId = null;
            errorMessage = error?.message ?? "Could not start sign-in";
            return;
        }
        // Navigates away — no need to reset oidcBusyId, the provider's
        // authorization page replaces this one.
        window.location.href = data.url;
    }
</script>

<svelte:head><title>Sign in - Riven</title></svelte:head>

<!-- Theme Switcher (available pre-login on desktop & mobile) -->
<div
    class="border-border/60 bg-card/70 fixed top-4 right-4 z-20 rounded-xl border shadow-sm backdrop-blur-md sm:top-6 sm:right-6">
    <ThemeSwitcher side="bottom" align="end" />
</div>

{#snippet animatedPrismBackdrop()}
    <div class="pointer-events-none absolute inset-0 overflow-hidden" aria-hidden="true">
        <!-- Subtle architectural dot mesh -->
        <div class="login-dot-mesh absolute inset-0 opacity-35"></div>

        <!-- Drifting ambient theme orbs (lit canvas behind the dark overlapping panes) -->
        <div
            class="login-orb-a bg-primary/35 absolute -top-24 -left-20 size-[28rem] rounded-full blur-3xl">
        </div>
        <div
            class="login-orb-b bg-accent/35 absolute -right-20 -bottom-24 size-[26rem] rounded-full blur-3xl">
        </div>
        <div
            class="login-orb-c bg-primary/25 absolute top-1/3 left-1/4 size-[24rem] rounded-full blur-3xl">
        </div>

        <!-- Multi-layer moving & overlapping smoked-glass shapes (overlaps darken) -->
        <svg
            aria-hidden="true"
            viewBox="0 0 640 800"
            preserveAspectRatio="xMidYMid slice"
            class="absolute inset-0 h-full w-full">
            <!-- Deep background overlapping shards -->
            <g class="prism-drift-1">
                <polygon
                    points="-60,790 350,240 680,650 680,860"
                    fill="var(--background)"
                    fill-opacity="0.38"
                    stroke="var(--primary)"
                    stroke-opacity="0.28"
                    stroke-width="1" />
            </g>
            <g class="prism-drift-2">
                <polygon
                    points="60,840 490,170 720,440 720,840"
                    fill="var(--background)"
                    fill-opacity="0.42"
                    stroke="var(--accent)"
                    stroke-opacity="0.3"
                    stroke-width="1" />
            </g>
            <g class="prism-drift-3">
                <polygon
                    points="-80,340 280,-40 460,260 120,520"
                    fill="var(--background)"
                    fill-opacity="0.35"
                    stroke="var(--accent)"
                    stroke-opacity="0.24"
                    stroke-width="1" />
            </g>

            <!-- Midground overlapping diamonds, hexagons & angled planes -->
            <g class="prism-orbit-1">
                <polygon
                    points="420,70 570,220 420,370 270,220"
                    fill="var(--background)"
                    fill-opacity="0.42"
                    stroke="var(--primary)"
                    stroke-opacity="0.34"
                    stroke-width="1.2" />
            </g>
            <g class="prism-orbit-2">
                <polygon
                    points="340,260 470,335 470,485 340,560 210,485 210,335"
                    fill="var(--background)"
                    fill-opacity="0.4"
                    stroke="var(--accent)"
                    stroke-opacity="0.3"
                    stroke-width="1.2" />
            </g>
            <g class="prism-drift-4">
                <polygon
                    points="90,420 260,310 380,470 210,590"
                    fill="var(--background)"
                    fill-opacity="0.42"
                    stroke="var(--primary)"
                    stroke-opacity="0.3"
                    stroke-width="1" />
            </g>
            <g class="prism-drift-5">
                <polygon
                    points="460,440 620,360 660,560 490,630"
                    fill="var(--background)"
                    fill-opacity="0.38"
                    stroke="var(--primary)"
                    stroke-opacity="0.26"
                    stroke-width="1" />
            </g>

            <!-- Foreground overlapping smoked shards & crisp edges -->
            <g class="prism-orbit-3">
                <polygon
                    points="120,130 250,230 140,360 10,250"
                    fill="var(--background)"
                    fill-opacity="0.36"
                    stroke="var(--foreground)"
                    stroke-opacity="0.18"
                    stroke-width="1" />
            </g>
            <g class="prism-orbit-4">
                <polygon
                    points="490,140 590,310 390,310"
                    fill="var(--background)"
                    fill-opacity="0.38"
                    stroke="var(--primary)"
                    stroke-opacity="0.36"
                    stroke-width="1.2" />
            </g>
            <g class="prism-drift-6">
                <polygon
                    points="220,560 320,620 260,730 150,670"
                    fill="var(--background)"
                    fill-opacity="0.42"
                    stroke="var(--foreground)"
                    stroke-opacity="0.18"
                    stroke-width="1" />
            </g>
            <g class="prism-orbit-5">
                <polygon
                    points="70,490 165,545 165,655 70,710 -25,655 -25,545"
                    fill="var(--background)"
                    fill-opacity="0.36"
                    stroke="var(--primary)"
                    stroke-opacity="0.26"
                    stroke-width="1" />
            </g>

            <!-- Shimmering diagonal light beams -->
            <line
                x1="-60"
                y1="520"
                x2="700"
                y2="140"
                stroke="var(--primary)"
                stroke-opacity="0.24"
                stroke-width="1"
                class="prism-beam" />
            <line
                x1="-40"
                y1="610"
                x2="720"
                y2="230"
                stroke="var(--accent)"
                stroke-opacity="0.2"
                stroke-width="1"
                class="prism-beam-delayed" />
            <line
                x1="-80"
                y1="260"
                x2="680"
                y2="640"
                stroke="var(--primary)"
                stroke-opacity="0.16"
                stroke-width="1"
                class="prism-beam-cross" />
            <line
                x1="120"
                y1="-40"
                x2="560"
                y2="840"
                stroke="var(--accent)"
                stroke-opacity="0.14"
                stroke-width="1"
                class="prism-beam-delayed" />
        </svg>

        <!-- Edge vignette -->
        <div
            class="from-background/80 via-transparent to-background/40 absolute inset-0 bg-linear-to-t">
        </div>
    </div>
{/snippet}

<div
    class={cn(
        "grid min-h-svh transition-all duration-400 ease-out lg:grid-cols-[1fr_2fr]",
        enteringApp && "scale-[0.985] opacity-0"
    )}>
    <!-- Desktop Left Editorial Hero -->
    <section
        class="border-border/60 bg-card/40 relative hidden flex-col justify-between overflow-hidden border-r p-10 xl:p-12 lg:flex">
        {@render animatedPrismBackdrop()}

        <!-- Brand Pill -->
        <div class="relative z-10 flex items-center gap-3">
            <span
                class="border-primary/40 bg-primary/15 text-primary flex size-9 items-center justify-center rounded-xl border shadow-[0_0_20px_color-mix(in_oklab,var(--primary)_25%,transparent)]">
                <Mountain class="size-4" />
            </span>
            <span class="text-foreground font-mono text-sm font-bold tracking-[0.2em] uppercase">
                Riven Media
            </span>
        </div>

        <!-- Editorial Headline -->
        <div class="relative z-10 max-w-md space-y-6">
            <h1 class="text-foreground text-5xl leading-[1.05] font-bold tracking-tight xl:text-6xl">
                Your media,<br />
                <span class="text-primary">unified.</span>
            </h1>
            <p class="text-muted-foreground text-base leading-relaxed">
                Stream, discover, and manage your library from one fast, private gateway.
            </p>
            <div class="flex flex-wrap gap-2 pt-1">
                {#each ["Library", "Requests", "Automate"] as pill (pill)}
                    <span
                        class="border-border/70 bg-background/50 text-foreground/80 rounded-lg border px-3 py-1 font-mono text-xs backdrop-blur-sm">
                        {pill}
                    </span>
                {/each}
            </div>
        </div>

        <!-- Minimal Footer -->
        <div class="relative z-10 flex items-center gap-2">
            <span class="bg-primary size-1.5 rounded-full"></span>
            <span class="text-muted-foreground font-mono text-xs tracking-wider uppercase">
                Private Self-Hosted Instance
            </span>
        </div>
    </section>

    <!-- Right Auth Column (full width on mobile) -->
    <div class="bg-background flex flex-col">
        <!-- Mobile Compact Animated Hero Banner -->
        <header
            class="border-border/60 bg-card/40 relative overflow-hidden border-b px-6 py-8 lg:hidden">
            {@render animatedPrismBackdrop()}
            <div class="relative z-10 mx-auto max-w-md space-y-3">
                <div class="flex items-center gap-2.5">
                    <span
                        class="border-primary/40 bg-primary/15 text-primary flex size-7 items-center justify-center rounded-lg border">
                        <Mountain class="size-3.5" />
                    </span>
                    <span class="text-primary font-mono text-xs font-bold tracking-[0.2em] uppercase">
                        Riven Media
                    </span>
                </div>
                <h1 class="text-foreground text-2xl font-bold tracking-tight">
                    Your media, <span class="text-primary">unified.</span>
                </h1>
                <p class="text-muted-foreground text-sm">
                    Sign in to access your Riven library.
                </p>
            </div>
        </header>

        <!-- Clean Auth Form Container -->
        <main
            class="flex flex-1 items-center justify-center p-6 sm:p-10 lg:justify-start lg:pl-14 xl:pl-20">
            <Tabs.Root bind:value={activeTab} class="w-full max-w-sm">
                {#if signUpAvailable}
                    <Tabs.List class="mb-6 w-full">
                        <Tabs.Trigger value="signup">Create account</Tabs.Trigger>
                        <Tabs.Trigger value="login">Sign in</Tabs.Trigger>
                    </Tabs.List>
                {/if}

                <Tabs.Content value="login" class="space-y-6">
                    <div class="hidden space-y-1.5 lg:block">
                        <h2 class="text-foreground text-2xl font-bold tracking-tight">
                            {greeting}
                        </h2>
                        <p class="text-muted-foreground text-sm">
                            {passwordLoginEnabled
                                ? "Sign in to continue to your library."
                                : "Sign in with a passkey or linked provider."}
                        </p>
                    </div>

                    {#if authStatusLoaded && passwordLoginEnabled}
                        <form onsubmit={signIn} class="space-y-4">
                            <div class="space-y-2">
                                <Label for="username">Username</Label>
                                <Input
                                    id="username"
                                    name="username"
                                    autocomplete="username webauthn"
                                    placeholder="Enter your username"
                                    bind:value={username}
                                    disabled={submitting || enteringApp}
                                    class="h-10"
                                    required />
                            </div>
                            <div class="space-y-2">
                                <Label for="password">Password</Label>
                                <div class="relative">
                                    <Input
                                        id="password"
                                        name="password"
                                        type={showPassword ? "text" : "password"}
                                        autocomplete="current-password webauthn"
                                        placeholder="Enter your password"
                                        bind:value={password}
                                        disabled={submitting || enteringApp}
                                        class="h-10 pr-10"
                                        required />
                                    <button
                                        type="button"
                                        aria-label={showPassword ? "Hide password" : "Show password"}
                                        onclick={() => (showPassword = !showPassword)}
                                        class="text-muted-foreground hover:text-foreground absolute top-1/2 right-2.5 -translate-y-1/2 rounded p-1 transition-colors">
                                        {#if showPassword}
                                            <EyeOff class="size-4" />
                                        {:else}
                                            <Eye class="size-4" />
                                        {/if}
                                    </button>
                                </div>
                            </div>

                            {#if errorMessage && activeTab === "login"}
                                <p
                                    class="border-destructive/30 bg-destructive/10 text-destructive rounded-lg border px-3 py-2 text-sm"
                                    role="alert">
                                    {errorMessage}
                                </p>
                            {/if}

                            <Button
                                type="submit"
                                class="h-10 w-full gap-2 font-semibold"
                                disabled={submitting || enteringApp}>
                                {#if enteringApp}
                                    <Check class="size-4" />
                                    {greeting}
                                {:else if submitting}
                                    <LoaderCircle class="size-4 animate-spin" />
                                    Signing in…
                                {:else}
                                    Sign in
                                {/if}
                            </Button>
                        </form>

                        <div class="relative">
                            <div class="absolute inset-0 flex items-center" aria-hidden="true">
                                <span class="border-border w-full border-t"></span>
                            </div>
                            <div class="relative flex justify-center text-xs uppercase">
                                <span
                                    class="bg-background text-muted-foreground px-3 font-mono text-[11px] tracking-wider">
                                    Or continue with
                                </span>
                            </div>
                        </div>
                    {:else if errorMessage && activeTab === "login"}
                        <p
                            class="border-destructive/30 bg-destructive/10 text-destructive rounded-lg border px-3 py-2 text-sm"
                            role="alert">
                            {errorMessage}
                        </p>
                    {/if}

                    <div class="flex flex-col gap-2.5">
                        {#if passkeysAvailable}
                            <Button
                                variant={passwordLoginEnabled ? "outline" : "default"}
                                class="h-10 w-full justify-center gap-2 font-semibold"
                                type="button"
                                disabled={passkeyBusy || enteringApp}
                                onclick={signInWithPasskey}>
                                <Fingerprint class="size-4" />
                                {passkeyBusy
                                    ? "Waiting for your device…"
                                    : "Sign in with a passkey"}
                            </Button>
                        {/if}
                        <Button
                            variant="outline"
                            class="h-10 w-full justify-center gap-2"
                            type="button"
                            disabled={plexBusy || enteringApp}
                            onclick={signInWithPlex}>
                            <svg
                                xmlns="http://www.w3.org/2000/svg"
                                viewBox="0 0 512 512"
                                aria-hidden="true"
                                class="size-4">
                                <path
                                    d="M256 70H148l108 186-108 186h108l108-186z"
                                    fill="currentColor" />
                            </svg>
                            {plexBusy ? "Waiting for Plex…" : "Sign in with Plex"}
                        </Button>
                        {#each oidcProviders as provider (provider.id)}
                            <Button
                                variant="outline"
                                class="h-10 w-full justify-center gap-2"
                                type="button"
                                disabled={oidcBusyId !== null || enteringApp}
                                onclick={() => signInWithOidc(provider.id)}>
                                <KeyRound class="size-4" />
                                {oidcBusyId === provider.id
                                    ? "Redirecting…"
                                    : `Sign in with ${provider.name}`}
                            </Button>
                        {/each}
                    </div>
                </Tabs.Content>

                {#if signUpAvailable}
                    <Tabs.Content value="signup" class="space-y-6">
                        <div class="space-y-1.5">
                            <h2 class="text-foreground text-2xl font-bold tracking-tight">
                                Create admin account
                            </h2>
                            <p class="text-muted-foreground text-sm">
                                This instance has no users yet. The account you create here becomes
                                the administrator.
                            </p>
                        </div>

                        <form onsubmit={signUp} class="space-y-4">
                            <div class="space-y-2">
                                <Label for="signUpUsername">Username</Label>
                                <Input
                                    id="signUpUsername"
                                    autocomplete="username"
                                    bind:value={signUpUsername}
                                    class="h-10"
                                    required />
                            </div>
                            <div class="space-y-2">
                                <Label for="signUpEmail">Email</Label>
                                <Input
                                    id="signUpEmail"
                                    type="email"
                                    autocomplete="email"
                                    bind:value={signUpEmail}
                                    class="h-10"
                                    required />
                            </div>
                            <div class="space-y-2">
                                <Label for="signUpPassword">Password</Label>
                                <Input
                                    id="signUpPassword"
                                    type="password"
                                    autocomplete="new-password"
                                    minlength={8}
                                    bind:value={signUpPassword}
                                    class="h-10"
                                    required />
                            </div>
                            <div class="space-y-2">
                                <Label for="signUpConfirm">Confirm password</Label>
                                <Input
                                    id="signUpConfirm"
                                    type="password"
                                    autocomplete="new-password"
                                    bind:value={signUpConfirm}
                                    class="h-10"
                                    required />
                            </div>
                            {#if errorMessage && activeTab === "signup"}
                                <p
                                    class="border-destructive/30 bg-destructive/10 text-destructive rounded-lg border px-3 py-2 text-sm"
                                    role="alert">
                                    {errorMessage}
                                </p>
                            {/if}
                            <Button
                                type="submit"
                                class="h-10 w-full font-semibold"
                                disabled={submitting || enteringApp}>
                                {submitting ? "Creating…" : "Create admin account"}
                            </Button>
                        </form>
                    </Tabs.Content>
                {/if}
            </Tabs.Root>
        </main>
    </div>
</div>

<!-- Smooth transition veil from login -> home -->
{#if enteringApp}
    <div
        class="bg-background/95 animate-in fade-in fixed inset-0 z-50 flex flex-col items-center justify-center gap-4 backdrop-blur-xl duration-300"
        aria-live="polite">
        <div class="relative flex items-center justify-center">
            <span
                class="border-primary/40 bg-primary/15 text-primary relative z-10 flex size-14 items-center justify-center rounded-2xl border shadow-[0_0_32px_color-mix(in_oklab,var(--primary)_40%,transparent)]">
                <Mountain class="size-7" />
            </span>
            <span
                class="border-primary/40 absolute size-14 animate-ping rounded-2xl border opacity-50">
            </span>
        </div>
        <p class="text-muted-foreground font-mono text-xs tracking-[0.2em] uppercase">
            Entering Riven…
        </p>
    </div>
{/if}

<style>
    .login-dot-mesh {
        background-image: radial-gradient(
            circle at 1px 1px,
            color-mix(in oklab, var(--foreground) 14%, transparent) 1px,
            transparent 0
        );
        background-size: 28px 28px;
    }

    @keyframes orbDriftA {
        0%,
        100% {
            transform: translate3d(0, 0, 0) scale(1);
        }
        50% {
            transform: translate3d(36px, 28px, 0) scale(1.08);
        }
    }

    @keyframes orbDriftB {
        0%,
        100% {
            transform: translate3d(0, 0, 0) scale(1);
        }
        50% {
            transform: translate3d(-32px, -24px, 0) scale(1.1);
        }
    }

    @keyframes orbDriftC {
        0%,
        100% {
            transform: translate3d(0, 0, 0) scale(0.95);
        }
        50% {
            transform: translate3d(-28px, 34px, 0) scale(1.12);
        }
    }

    @keyframes prismDriftA {
        0%,
        100% {
            transform: translate3d(0, 0, 0) rotate(0deg);
        }
        33% {
            transform: translate3d(24px, -22px, 0) rotate(2.5deg);
        }
        66% {
            transform: translate3d(-14px, 16px, 0) rotate(-1.5deg);
        }
    }

    @keyframes prismDriftB {
        0%,
        100% {
            transform: translate3d(0, 0, 0) rotate(0deg);
        }
        33% {
            transform: translate3d(-26px, 20px, 0) rotate(-3deg);
        }
        66% {
            transform: translate3d(18px, -14px, 0) rotate(2deg);
        }
    }

    @keyframes prismOrbit {
        0% {
            transform: translate3d(0, 0, 0) rotate(0deg) scale(1);
        }
        50% {
            transform: translate3d(28px, -30px, 0) rotate(12deg) scale(1.05);
        }
        100% {
            transform: translate3d(0, 0, 0) rotate(0deg) scale(1);
        }
    }

    @keyframes prismOrbitReverse {
        0% {
            transform: translate3d(0, 0, 0) rotate(0deg) scale(1);
        }
        50% {
            transform: translate3d(-30px, 26px, 0) rotate(-14deg) scale(0.95);
        }
        100% {
            transform: translate3d(0, 0, 0) rotate(0deg) scale(1);
        }
    }

    @keyframes beamPulse {
        0%,
        100% {
            opacity: 0.25;
        }
        50% {
            opacity: 0.9;
        }
    }

    .login-orb-a {
        animation: orbDriftA 18s ease-in-out infinite;
    }

    .login-orb-b {
        animation: orbDriftB 22s ease-in-out infinite;
    }

    .login-orb-c {
        animation: orbDriftC 16s ease-in-out -5s infinite;
    }

    .prism-drift-1,
    .prism-drift-2,
    .prism-drift-3,
    .prism-drift-4,
    .prism-drift-5,
    .prism-drift-6,
    .prism-orbit-1,
    .prism-orbit-2,
    .prism-orbit-3,
    .prism-orbit-4,
    .prism-orbit-5 {
        transform-box: fill-box;
        transform-origin: center;
    }

    .prism-drift-1 {
        animation: prismDriftA 22s ease-in-out -3s infinite;
    }

    .prism-drift-2 {
        animation: prismDriftB 18s ease-in-out -7s infinite;
    }

    .prism-drift-3 {
        animation: prismDriftA 24s ease-in-out -11s infinite;
    }

    .prism-drift-4 {
        animation: prismDriftB 15s ease-in-out -4s infinite;
    }

    .prism-drift-5 {
        animation: prismDriftA 17s ease-in-out -9s infinite;
    }

    .prism-drift-6 {
        animation: prismDriftB 19s ease-in-out -2s infinite;
    }

    .prism-orbit-1 {
        animation: prismOrbit 14s ease-in-out -2s infinite;
    }

    .prism-orbit-2 {
        animation: prismOrbitReverse 20s ease-in-out -8s infinite;
    }

    .prism-orbit-3 {
        animation: prismOrbit 16s ease-in-out -6s infinite;
    }

    .prism-orbit-4 {
        animation: prismOrbitReverse 13s ease-in-out -1s infinite;
    }

    .prism-orbit-5 {
        animation: prismOrbit 21s ease-in-out -10s infinite;
    }

    .prism-beam {
        animation: beamPulse 7s ease-in-out infinite;
    }

    .prism-beam-delayed {
        animation: beamPulse 7s ease-in-out -3.5s infinite;
    }

    .prism-beam-cross {
        animation: beamPulse 9s ease-in-out -2s infinite;
    }

    @media (prefers-reduced-motion: reduce) {
        .login-orb-a,
        .login-orb-b,
        .login-orb-c,
        .prism-drift-1,
        .prism-drift-2,
        .prism-drift-3,
        .prism-drift-4,
        .prism-drift-5,
        .prism-drift-6,
        .prism-orbit-1,
        .prism-orbit-2,
        .prism-orbit-3,
        .prism-orbit-4,
        .prism-orbit-5,
        .prism-beam,
        .prism-beam-delayed,
        .prism-beam-cross {
            animation: none;
        }
    }
</style>
