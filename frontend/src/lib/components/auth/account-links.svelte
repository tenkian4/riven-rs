<script lang="ts">
    import * as Card from "#lib/components/ui/card/index.js";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import KeyRound from "@lucide/svelte/icons/key-round";
    import Link2 from "@lucide/svelte/icons/link-2";
    import Link2Off from "@lucide/svelte/icons/link-2-off";
    import ShieldCheck from "@lucide/svelte/icons/shield-check";
    import Tv from "@lucide/svelte/icons/tv";
    import Globe from "@lucide/svelte/icons/globe";
    import {
        authClient,
        type LinkedAccount,
        type OidcProviderSummary
    } from "#lib/auth-client.js";
    import { toast } from "svelte-sonner";
    import { refreshAll } from "$app/navigation";

    let {
        accounts,
        oidcProviders = []
    }: {
        accounts: LinkedAccount[];
        oidcProviders?: OidcProviderSummary[];
    } = $props();

    type ProviderEntry = {
        id: string;
        name: string;
        kind: "credential" | "plex" | "oidc" | "other";
        linkable: boolean;
    };

    const providers = $derived.by<ProviderEntry[]>(() => {
        const list: ProviderEntry[] = [
            { id: "credential", name: "Password", kind: "credential", linkable: false }
        ];
        const seen = new Set<string>(["credential"]);

        for (const oidc of oidcProviders) {
            if (seen.has(oidc.id)) continue;
            seen.add(oidc.id);
            list.push({ id: oidc.id, name: oidc.name, kind: "oidc", linkable: true });
        }

        list.push({ id: "plex", name: "Plex", kind: "plex", linkable: true });
        seen.add("plex");

        // Include any already-linked external provider that wasn't in the discovery list
        // (e.g. a renamed or temporarily unreachable OIDC provider) so nothing is hidden.
        for (const acc of accounts) {
            if (seen.has(acc.provider_id)) continue;
            seen.add(acc.provider_id);
            list.push({
                id: acc.provider_id,
                name: acc.provider_id,
                kind: "other",
                linkable: false
            });
        }

        return list;
    });

    let busy = $state<string | null>(null);

    function linked(providerId: string) {
        return accounts.find((account) => account.provider_id === providerId);
    }

    async function unlink(provider: ProviderEntry) {
        busy = provider.id;
        const { error } = await authClient.unlinkAccount({ provider_id: provider.id });
        busy = null;

        if (error) {
            toast.error(error.message);
            return;
        }
        toast.success(`${provider.name} unlinked.`);
        await refreshAll();
    }

    async function linkOidc(provider: ProviderEntry) {
        busy = provider.id;
        const { data, error } = await authClient.signIn.social({
            provider: provider.id,
            callback_url: "/auth"
        });
        if (error || !data?.url) {
            busy = null;
            toast.error(error?.message ?? `Could not start ${provider.name} sign-in`);
            return;
        }
        window.location.href = data.url;
    }

    /**
     * The same PIN dance the login page runs. Linking is by confirmed email on
     * riven's side, so this attaches Plex to whichever local account shares the
     * address — it never creates one.
     */
    async function linkPlex() {
        // Opened before the await: a popup opened afterwards is blocked, because
        // by then the click is no longer what caused it.
        const plexTab = window.open("", "_blank");
        busy = "plex";

        const { data, error } = await authClient.plex.start();
        if (error || !data) {
            plexTab?.close();
            busy = null;
            toast.error(error?.message ?? "Could not start Plex sign-in");
            return;
        }
        if (!plexTab) {
            busy = null;
            toast.info("Allow pop-ups to link Plex, then try again.");
            return;
        }
        plexTab.location.href = data.auth_url;

        const deadline = Date.now() + 3 * 60 * 1000;
        while (Date.now() < deadline) {
            await new Promise((resolve) => setTimeout(resolve, 2000));
            const { data: status, error: pollError } = await authClient.plex.poll(data.handle);
            if (pollError) {
                busy = null;
                toast.error(pollError.message);
                return;
            }
            if (status && !status.pending) {
                plexTab.close();
                busy = null;
                toast.success("Plex linked successfully.");
                await refreshAll();
                return;
            }
        }

        plexTab.close();
        busy = null;
        toast.error("Plex linking timed out");
    }
</script>

<Card.Root class="border-border/80 bg-card/80 flex flex-col gap-5 py-5">
    <Card.Header class="px-5">
        <div class="flex items-start gap-3">
            <div
                class="bg-primary/10 text-primary flex size-9 shrink-0 items-center justify-center rounded-lg">
                <Link2 class="size-4" />
            </div>
            <div class="min-w-0">
                <Card.Title class="text-base font-semibold">Connected Accounts</Card.Title>
                <Card.Description class="mt-0.5 text-sm">
                    Manage your local, OIDC, and external sign-in providers.
                </Card.Description>
            </div>
        </div>
    </Card.Header>

    <Card.Content class="px-5">
        <div class="divide-border/60 flex flex-col divide-y">
            {#each providers as provider (provider.id)}
                {@const account = linked(provider.id)}
                {@const isLastMethod = account && accounts.length <= 1}
                <div class="flex items-center justify-between gap-3 py-3 first:pt-0 last:pb-0">
                    <div class="flex min-w-0 items-center gap-3">
                        <div
                            class="bg-muted text-muted-foreground flex size-8 shrink-0 items-center justify-center rounded-md">
                            {#if provider.kind === "credential"}
                                <KeyRound class="size-4" />
                            {:else if provider.kind === "plex"}
                                <Tv class="size-4" />
                            {:else if provider.kind === "oidc"}
                                <ShieldCheck class="size-4" />
                            {:else}
                                <Globe class="size-4" />
                            {/if}
                        </div>
                        <div class="min-w-0">
                            <div class="flex items-center gap-2">
                                <span class="truncate text-sm font-medium">{provider.name}</span>
                                {#if account}
                                    <Badge variant="secondary" class="text-[11px]">Connected</Badge>
                                {:else}
                                    <span class="text-muted-foreground text-xs">Not connected</span>
                                {/if}
                            </div>
                            {#if provider.kind === "oidc"}
                                <p class="text-muted-foreground text-xs">OpenID Connect</p>
                            {/if}
                        </div>
                    </div>

                    {#if account}
                        {#if provider.kind !== "credential"}
                            <Button
                                variant="outline"
                                size="sm"
                                class="text-destructive hover:bg-destructive/10 hover:text-destructive shrink-0"
                                disabled={busy === provider.id || isLastMethod}
                                title={isLastMethod
                                    ? "You can't unlink your last sign-in method"
                                    : undefined}
                                onclick={() => unlink(provider)}>
                                <Link2Off class="mr-1.5 size-3.5" />
                                Unlink
                            </Button>
                        {/if}
                    {:else if provider.linkable}
                        <Button
                            variant="secondary"
                            size="sm"
                            class="shrink-0"
                            disabled={busy === provider.id}
                            onclick={() =>
                                provider.kind === "plex" ? linkPlex() : linkOidc(provider)}>
                            <Link2 class="mr-1.5 size-3.5" />
                            {busy === provider.id
                                ? provider.kind === "plex"
                                    ? "Waiting…"
                                    : "Redirecting…"
                                : "Connect"}
                        </Button>
                    {/if}
                </div>
            {/each}
        </div>
    </Card.Content>
</Card.Root>
