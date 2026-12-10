<script lang="ts">
    import type { PageProps } from "./$types";
    import { authClient } from "#lib/auth-client.js";
    import { goto, invalidateAll } from "$app/navigation";
    import { resolve } from "$app/paths";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import { Label } from "#lib/components/ui/label/index.js";
    import * as Card from "#lib/components/ui/card/index.js";
    import * as AlertDialog from "#lib/components/ui/alert-dialog/index.js";
    import * as Avatar from "#lib/components/ui/avatar/index.js";
    import Passkeys from "#lib/components/auth/passkeys.svelte";
    import PasswordChangeForm from "#lib/components/auth/password-change-form.svelte";
    import SetPasswordForm from "#lib/components/auth/set-password-form.svelte";
    import EmailChangeForm from "#lib/components/auth/email-change-form.svelte";
    import AccountLinks from "#lib/components/auth/account-links.svelte";
    import UpdateUserForm from "#lib/components/auth/update-user-form.svelte";
    import * as dateUtils from "#lib/utils/date.js";
    import { getInitials } from "#lib/utils.js";
    import { toast } from "svelte-sonner";
    import PageShell from "#lib/components/page-shell.svelte";
    import Calendar from "@lucide/svelte/icons/calendar";
    import Laptop from "@lucide/svelte/icons/laptop";
    import LogOut from "@lucide/svelte/icons/log-out";
    import Shield from "@lucide/svelte/icons/shield";
    import Trash2 from "@lucide/svelte/icons/trash-2";

    let { data }: PageProps = $props();

    const displayName = $derived(data.user?.display_username ?? data.user?.username ?? "");

    /**
     * Every riven account has a `credential` row unless it was created purely
     * through Plex, OIDC or a passkey. Those get the set-password form instead of
     * the change-password one, until they have a password.
     */
    const hasCredentialProvider = $derived(
        data.accounts.some((account) => account.provider_id === "credential")
    );

    const linkedMethodCount = $derived(new Set(data.accounts.map((a) => a.provider_id)).size);

    let deleteOpen = $state(false);
    let deletePassword = $state("");
    let deleting = $state(false);

    async function signOut() {
        await authClient.signOut();
        await goto(resolve("auth/login"));
    }

    async function deleteAccount(event: MouseEvent) {
        event.preventDefault();
        deleting = true;
        const { error } = await authClient.deleteUser({ password: deletePassword });
        deleting = false;

        if (error) {
            toast.error(error.message);
            return;
        }
        deleteOpen = false;
        await goto(resolve("auth/login"));
    }
</script>

<svelte:head>
    <title>Profile - Riven</title>
</svelte:head>

<PageShell width="narrow">
    <!-- Hero Identity Card -->
    <section
        class="border-border bg-card relative overflow-hidden rounded-xl border p-6 shadow-sm">
        <div
            class="bg-primary/10 pointer-events-none absolute -top-24 -right-24 size-64 rounded-full blur-3xl">
        </div>

        <div
            class="relative z-10 flex flex-col gap-6 lg:flex-row lg:items-center lg:justify-between">
            <div class="flex flex-col gap-4 sm:flex-row sm:items-center">
                <Avatar.Root
                    class="ring-primary/40 ring-offset-card size-18 shrink-0 text-xl ring-2 ring-offset-2">
                    {#if data.user?.image}
                        <Avatar.Image src={data.user.image} alt={displayName} />
                    {/if}
                    <Avatar.Fallback class="bg-primary text-primary-foreground font-semibold">
                        {getInitials(displayName)}
                    </Avatar.Fallback>
                </Avatar.Root>

                <div class="min-w-0">
                    <div class="flex flex-wrap items-center gap-2.5">
                        <h1 class="text-3xl font-bold tracking-tight">{displayName}</h1>
                        {#if data.user?.role}
                            <Badge variant="default" class="capitalize">
                                {data.user.role}
                            </Badge>
                        {/if}
                    </div>
                    <p class="text-muted-foreground mt-1 text-sm break-all">
                        {data.user?.email ?? ""}
                    </p>

                    <div
                        class="text-muted-foreground mt-3 flex flex-wrap items-center gap-x-4 gap-y-1.5 text-xs">
                        <span class="inline-flex items-center gap-1.5">
                            <Calendar class="size-3.5" />
                            Joined {dateUtils.formatDate(data.user?.created_at) ?? "Unknown"}
                        </span>
                        <span class="inline-flex items-center gap-1.5 tabular-nums">
                            <Shield class="size-3.5" />
                            {linkedMethodCount} sign-in method{linkedMethodCount === 1 ? "" : "s"}
                        </span>
                        <span class="inline-flex items-center gap-1.5 tabular-nums">
                            <Laptop class="size-3.5" />
                            {data.sessions.length} active session{data.sessions.length === 1
                                ? ""
                                : "s"}
                        </span>
                    </div>
                </div>
            </div>

            <div class="flex flex-col gap-2 sm:flex-row">
                <Button variant="secondary" class="w-full sm:w-auto" onclick={signOut}>
                    <LogOut class="mr-2 size-4" />
                    Logout
                </Button>

                <AlertDialog.Root bind:open={deleteOpen}>
                    <AlertDialog.Trigger>
                        {#snippet child({ props })}
                            <Button
                                variant="outline"
                                class="border-destructive/40 text-destructive hover:bg-destructive/10 hover:text-destructive w-full sm:w-auto"
                                {...props}>
                                <Trash2 class="mr-2 size-4" />
                                Delete Account
                            </Button>
                        {/snippet}
                    </AlertDialog.Trigger>
                    <AlertDialog.Content>
                        <AlertDialog.Header>
                            <AlertDialog.Title>Delete your account?</AlertDialog.Title>
                            <AlertDialog.Description>
                                This removes your user, its sessions and its passkeys. Library
                                content is untouched. This cannot be undone.
                            </AlertDialog.Description>
                        </AlertDialog.Header>
                        {#if !hasCredentialProvider}
                            <p class="text-muted-foreground text-sm">
                                This account has no password yet. Close this and set one first, then
                                delete the account.
                            </p>
                        {/if}
                        <div class="space-y-2">
                            <Label for="deletePassword">Confirm with your password</Label>
                            <Input
                                id="deletePassword"
                                type="password"
                                autocomplete="current-password"
                                bind:value={deletePassword} />
                        </div>
                        <AlertDialog.Footer>
                            <AlertDialog.Cancel disabled={deleting}>Cancel</AlertDialog.Cancel>
                            <AlertDialog.Action
                                disabled={deleting || deletePassword.length === 0}
                                class="bg-destructive text-destructive-foreground hover:bg-destructive/90"
                                onclick={deleteAccount}>
                                {deleting ? "Deleting…" : "Delete account"}
                            </AlertDialog.Action>
                        </AlertDialog.Footer>
                    </AlertDialog.Content>
                </AlertDialog.Root>
            </div>
        </div>
    </section>

    <!-- 2-Column Bento Grid -->
    <div class="grid items-start gap-6 lg:grid-cols-2">
        <!-- Left column: Account identity & sessions -->
        <div class="space-y-6">
            <UpdateUserForm />
            <EmailChangeForm />

            <Card.Root class="border-border/80 bg-card/80 flex flex-col gap-5 py-5">
                <Card.Header class="px-5">
                    <div class="flex items-start gap-3">
                        <div
                            class="bg-primary/10 text-primary flex size-9 shrink-0 items-center justify-center rounded-lg">
                            <Laptop class="size-4" />
                        </div>
                        <div class="min-w-0">
                            <Card.Title class="text-base font-semibold">
                                Active Sessions
                            </Card.Title>
                            <Card.Description class="mt-0.5 text-sm">
                                Devices currently signed in to your account.
                            </Card.Description>
                        </div>
                    </div>
                </Card.Header>
                <Card.Content class="px-5">
                    {#if data.sessions.length === 0}
                        <p class="text-muted-foreground text-sm">No active sessions found.</p>
                    {:else}
                        <ul class="divide-border/60 divide-y">
                            {#each data.sessions as sess, index (sess.id)}
                                <li
                                    class="flex items-center justify-between gap-3 py-2.5 text-sm first:pt-0 last:pb-0">
                                    <span class="font-medium">Session {index + 1}</span>
                                    <span class="text-muted-foreground text-xs tabular-nums">
                                        Expires {dateUtils.formatDate(sess.expires_at) ??
                                            sess.expires_at}
                                    </span>
                                </li>
                            {/each}
                        </ul>
                    {/if}
                </Card.Content>
            </Card.Root>
        </div>

        <!-- Right column: Sign-in & security -->
        <div class="space-y-6">
            <AccountLinks accounts={data.accounts} oidcProviders={data.oidcProviders} />

            {#if hasCredentialProvider}
                <PasswordChangeForm />
            {:else}
                <SetPasswordForm onset={() => invalidateAll()} />
            {/if}

            <Passkeys />
        </div>
    </div>
</PageShell>
