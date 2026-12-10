<script lang="ts">
    import Check from "@lucide/svelte/icons/check";
    import Fingerprint from "@lucide/svelte/icons/fingerprint";
    import Pencil from "@lucide/svelte/icons/pencil";
    import X from "@lucide/svelte/icons/x";
    import { onMount } from "svelte";
    import { toast } from "svelte-sonner";

    import { authClient, type Passkey } from "#lib/auth-client.js";
    import { createScopedLogger } from "#lib/logger.js";
    import { browserSupportsPasskeys, PasskeyCancelledError } from "#lib/passkeys.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import * as Card from "#lib/components/ui/card/index.js";

    const logger = createScopedLogger("passkeys");

    let passkeys = $state.raw<Passkey[]>([]);
    let loading = $state(true);
    let registering = $state(false);
    let editingId = $state<string | null>(null);
    let editingName = $state("");
    let saving = $state(false);

    const supported = browserSupportsPasskeys();

    async function load() {
        loading = true;
        const { data, error } = await authClient.passkey.list();
        if (error) {
            logger.error("failed to list passkeys", error.message);
            passkeys = [];
        } else {
            passkeys = data ?? [];
        }
        loading = false;
    }

    onMount(() => {
        if (supported) void load();
        else loading = false;
    });

    async function addPasskey() {
        registering = true;
        try {
            const { error } = await authClient.passkey.add({ name: defaultPasskeyName() });
            if (error) {
                toast.error(error.message);
                return;
            }
            toast.success("Passkey registered.");
            await load();
        } catch (error) {
            if (!(error instanceof PasskeyCancelledError)) {
                logger.error("passkey registration failed", error);
                toast.error("Could not register that passkey.");
            }
        } finally {
            registering = false;
        }
    }

    /** A best guess at the device, so the list is not a column of "Unnamed". */
    function defaultPasskeyName() {
        const platform = navigator.userAgent.match(
            /(iPhone|iPad|Android|Macintosh|Windows|Linux)/
        )?.[1];
        return platform ? `${platform} passkey` : "Passkey";
    }

    function startEditing(passkey: Passkey) {
        editingId = passkey.id;
        editingName = passkey.name ?? "";
    }

    async function saveName(id: string) {
        const name = editingName.trim();
        if (!name) {
            toast.error("A passkey needs a name.");
            return;
        }
        saving = true;
        const { error } = await authClient.passkey.rename({ id, name });
        saving = false;
        if (error) {
            toast.error(error.message);
            return;
        }
        editingId = null;
        await load();
    }

    async function removePasskey(id: string) {
        const { error } = await authClient.passkey.remove({ id });
        if (error) {
            toast.error(error.message);
            return;
        }
        toast.success("Passkey removed.");
        await load();
    }
</script>

<Card.Root class="border-border/80 bg-card/80 flex flex-col gap-5 py-5">
    <Card.Header class="px-5">
        <div class="flex items-start gap-3">
            <div
                class="bg-primary/10 text-primary flex size-9 shrink-0 items-center justify-center rounded-lg">
                <Fingerprint class="size-4" />
            </div>
            <div class="min-w-0">
                <Card.Title class="text-base font-semibold">Passkeys</Card.Title>
                <Card.Description class="mt-0.5 text-sm">
                    Sign in with your device instead of a password. Bound to this hostname.
                </Card.Description>
            </div>
        </div>
    </Card.Header>

    <Card.Content class="space-y-4 px-5">
        {#if !supported}
            <p class="text-muted-foreground text-sm">This browser does not support passkeys.</p>
        {:else}
            {#if loading}
                <p class="text-muted-foreground text-sm">Loading…</p>
            {:else if passkeys.length === 0}
                <p class="text-muted-foreground text-sm">No passkeys registered yet.</p>
            {:else}
                <ul class="divide-border/60 divide-y">
                    {#each passkeys as passkey (passkey.id)}
                        <li class="flex items-center justify-between gap-3 py-3 first:pt-0 last:pb-0">
                            <Fingerprint class="text-muted-foreground size-4 shrink-0" />
                            <div class="min-w-0 flex-1">
                                {#if editingId === passkey.id}
                                    <Input
                                        bind:value={editingName}
                                        disabled={saving}
                                        class="h-8"
                                        aria-label="Passkey name" />
                                {:else}
                                    <p class="truncate text-sm font-medium">
                                        {passkey.name || "Unnamed passkey"}
                                    </p>
                                    <p class="text-muted-foreground text-xs">
                                        Added {new Date(passkey.created_at).toLocaleDateString()}
                                    </p>
                                {/if}
                            </div>
                            <div class="flex shrink-0 items-center gap-1.5">
                                {#if editingId === passkey.id}
                                    <Button
                                        size="icon"
                                        variant="ghost"
                                        class="size-8"
                                        disabled={saving}
                                        aria-label="Save name"
                                        onclick={() => saveName(passkey.id)}>
                                        <Check class="size-4" />
                                    </Button>
                                    <Button
                                        size="icon"
                                        variant="ghost"
                                        class="size-8"
                                        disabled={saving}
                                        aria-label="Cancel"
                                        onclick={() => (editingId = null)}>
                                        <X class="size-4" />
                                    </Button>
                                {:else}
                                    <Button
                                        size="icon"
                                        variant="ghost"
                                        class="size-8"
                                        aria-label="Rename passkey"
                                        onclick={() => startEditing(passkey)}>
                                        <Pencil class="size-4" />
                                    </Button>
                                    <Button
                                        size="sm"
                                        variant="destructive"
                                        onclick={() => removePasskey(passkey.id)}>
                                        Remove
                                    </Button>
                                {/if}
                            </div>
                        </li>
                    {/each}
                </ul>
            {/if}

            <Button variant="secondary" size="sm" disabled={registering} onclick={addPasskey}>
                <Fingerprint class="mr-2 size-4" />
                {registering ? "Waiting for your device…" : "Add a passkey"}
            </Button>
        {/if}
    </Card.Content>
</Card.Root>
