<script lang="ts">
    import { Input } from "#lib/components/ui/input/index.js";
    import { Label } from "#lib/components/ui/label/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as Avatar from "#lib/components/ui/avatar/index.js";
    import * as Table from "#lib/components/ui/table/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import * as AlertDialog from "#lib/components/ui/alert-dialog/index.js";
    import * as DropdownMenu from "#lib/components/ui/dropdown-menu/index.js";
    import * as Select from "#lib/components/ui/select/index.js";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { toast } from "svelte-sonner";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import Search from "@lucide/svelte/icons/search";
    import UserPlus from "@lucide/svelte/icons/user-plus";
    import Ellipsis from "@lucide/svelte/icons/ellipsis";
    import Pencil from "@lucide/svelte/icons/pencil";
    import KeyRound from "@lucide/svelte/icons/key-round";
    import LogOut from "@lucide/svelte/icons/log-out";
    import Trash2 from "@lucide/svelte/icons/trash-2";
    import Eye from "@lucide/svelte/icons/eye";
    import EyeOff from "@lucide/svelte/icons/eye-off";
    import { refreshAll } from "$app/navigation";
    import { authClient, type AuthUser } from "#lib/auth-client.js";
    import { createUserSchema } from "#lib/schemas/auth.js";
    import * as dateUtils from "#lib/utils/date.js";
    import { getInitials } from "#lib/utils.js";
    import { validateForm } from "./validate";

    let {
        users,
        currentUserId
    }: {
        users: AuthUser[];
        currentUserId: string;
    } = $props();

    const ROLE_OPTIONS = [
        { value: "user", label: "User" },
        { value: "manager", label: "Manager" },
        { value: "admin", label: "Admin" }
    ] as const;

    const ROLE_FILTER_OPTIONS = [
        { value: "all", label: "All roles" },
        ...ROLE_OPTIONS
    ] as const;

    let searchQuery = $state("");
    let roleFilter = $state("all");

    let changingRoleId = $state<string | null>(null);

    // Create user dialog
    let createOpen = $state(false);
    let createErrors = $state<Record<string, string>>({});
    let createSubmitting = $state(false);
    let createRole = $state("user");

    // Edit user dialog
    let editTarget = $state<AuthUser | null>(null);
    let editUsername = $state("");
    let editEmail = $state("");
    let editSubmitting = $state(false);

    // Reset password dialog
    let resetPwTarget = $state<AuthUser | null>(null);
    let resetPwValue = $state("");
    let resetPwConfirm = $state("");
    let resetPwVisible = $state(false);
    let resetPwSubmitting = $state(false);

    // Revoke sessions dialog
    let revokeTarget = $state<AuthUser | null>(null);
    let revoking = $state(false);

    // Delete user dialog
    let deleteTarget = $state<AuthUser | null>(null);
    let deletingId = $state<string | null>(null);

    const userLabel = (u: AuthUser | null) =>
        u?.display_username ?? u?.username ?? u?.email ?? u?.id ?? "this user";

    const counts = $derived.by(() => {
        let admins = 0;
        let managers = 0;
        let regular = 0;
        for (const u of users) {
            const role = (u.role ?? "user").toLowerCase();
            if (role === "admin") admins += 1;
            else if (role === "manager") managers += 1;
            else regular += 1;
        }
        return { total: users.length, admins, managers, regular };
    });

    const filteredUsers = $derived.by(() => {
        const q = searchQuery.trim().toLowerCase();
        return users.filter((u) => {
            const role = (u.role ?? "user").toLowerCase();
            if (roleFilter !== "all" && role !== roleFilter) return false;
            if (!q) return true;
            return (
                (u.username ?? "").toLowerCase().includes(q) ||
                (u.display_username ?? "").toLowerCase().includes(q) ||
                (u.email ?? "").toLowerCase().includes(q)
            );
        });
    });

    function providerBadges(user: AuthUser): string[] {
        const labels: string[] = [];
        for (const p of user.providers ?? []) {
            if (p === "credential") labels.push("Password");
            else if (p === "plex") labels.push("Plex");
            else if (p.startsWith("oidc:")) labels.push(`OIDC (${p.slice(5)})`);
            else labels.push(p);
        }
        const passkeys = user.passkey_count ?? 0;
        if (passkeys > 0) {
            labels.push(passkeys === 1 ? "Passkey" : `Passkeys (${passkeys})`);
        }
        return labels;
    }

    function formatCreatedAt(createdAt: string | null | undefined) {
        return dateUtils.formatDate(createdAt ?? undefined) ?? "Unknown";
    }

    async function handleCreateSubmit(event: SubmitEvent & { currentTarget: HTMLFormElement }) {
        event.preventDefault();
        const form = event.currentTarget;
        const result = validateForm(createUserSchema, form);
        createErrors = result.errors ?? {};
        if (!result.data) return;

        createSubmitting = true;
        const { error } = await authClient.admin.createUser({
            username: result.data.username,
            email: result.data.email,
            password: result.data.password,
            role: result.data.role
        });
        createSubmitting = false;

        if (error) {
            toast.error(error.message);
            return;
        }

        form.reset();
        createRole = "user";
        createErrors = {};
        createOpen = false;
        await refreshAll();
        toast.success("User created.");
    }

    async function changeRole(user: AuthUser, role: string) {
        changingRoleId = user.id;
        const { error } = await authClient.admin.updateUserRole({ user_id: user.id, role });
        changingRoleId = null;

        if (error) {
            toast.error(error.message);
            await refreshAll();
            return;
        }

        await refreshAll();
        toast.success("User role updated.");
    }

    function openEdit(user: AuthUser) {
        editTarget = user;
        editUsername = user.display_username ?? user.username ?? "";
        editEmail = user.email ?? "";
    }

    async function handleEditSubmit(event: SubmitEvent) {
        event.preventDefault();
        if (!editTarget) return;

        const payload: { user_id: string; username?: string; email?: string } = {
            user_id: editTarget.id
        };
        const trimmedUser = editUsername.trim();
        const trimmedEmail = editEmail.trim();
        if (trimmedUser && trimmedUser !== (editTarget.display_username ?? editTarget.username)) {
            payload.username = trimmedUser;
        }
        if (trimmedEmail && trimmedEmail !== (editTarget.email ?? "")) {
            payload.email = trimmedEmail;
        }
        if (!payload.username && !payload.email) {
            editTarget = null;
            return;
        }

        editSubmitting = true;
        const { error } = await authClient.admin.updateUser(payload);
        editSubmitting = false;

        if (error) {
            toast.error(error.message);
            return;
        }

        editTarget = null;
        await refreshAll();
        toast.success("User updated.");
    }

    function openResetPassword(user: AuthUser) {
        resetPwTarget = user;
        resetPwValue = "";
        resetPwConfirm = "";
        resetPwVisible = false;
    }

    async function handleResetPasswordSubmit(event: SubmitEvent) {
        event.preventDefault();
        if (!resetPwTarget) return;
        if (resetPwValue.length < 8) {
            toast.error("Password must be at least 8 characters.");
            return;
        }
        if (resetPwValue !== resetPwConfirm) {
            toast.error("Passwords do not match.");
            return;
        }

        resetPwSubmitting = true;
        const { data, error } = await authClient.admin.setUserPassword({
            user_id: resetPwTarget.id,
            new_password: resetPwValue
        });
        resetPwSubmitting = false;

        if (error) {
            toast.error(error.message);
            return;
        }

        const revoked = data?.revoked_sessions ?? 0;
        resetPwTarget = null;
        resetPwValue = "";
        resetPwConfirm = "";
        await refreshAll();
        toast.success(
            revoked > 0
                ? `Password reset and ${revoked} active session${revoked === 1 ? "" : "s"} revoked.`
                : "Password reset."
        );
    }

    async function confirmRevokeSessions(event: MouseEvent) {
        event.preventDefault();
        if (!revokeTarget) return;

        revoking = true;
        const { data, error } = await authClient.admin.revokeUserSessions({
            user_id: revokeTarget.id
        });
        revoking = false;
        revokeTarget = null;

        if (error) {
            toast.error(error.message);
            return;
        }

        const revoked = data?.revoked ?? 0;
        await refreshAll();
        toast.success(
            revoked > 0
                ? `Signed out ${revoked} active session${revoked === 1 ? "" : "s"}.`
                : "No other active sessions to revoke."
        );
    }

    async function confirmDeleteUser(event: MouseEvent) {
        event.preventDefault();
        if (!deleteTarget) return;
        const user = deleteTarget;

        deletingId = user.id;
        const { error } = await authClient.admin.removeUser({ user_id: user.id });
        deletingId = null;
        deleteTarget = null;

        if (error) {
            toast.error(error.message);
            return;
        }

        await refreshAll();
        toast.success("User deleted.");
    }
</script>

{#snippet userActionsMenu(user: AuthUser)}
    {@const isSelf = user.id === currentUserId}
    {@const sessions = user.active_sessions ?? 0}
    <DropdownMenu.Root>
        <DropdownMenu.Trigger>
            {#snippet child({ props })}
                <Button
                    variant="ghost"
                    size="icon"
                    class="size-8"
                    aria-label="Actions for {userLabel(user)}"
                    {...props}>
                    <Ellipsis class="size-4" />
                </Button>
            {/snippet}
        </DropdownMenu.Trigger>
        <DropdownMenu.Content align="end" class="w-48">
            <DropdownMenu.Item onclick={() => openEdit(user)}>
                <Pencil class="mr-2 size-4" />
                Edit user
            </DropdownMenu.Item>
            {#if !isSelf}
                <DropdownMenu.Item onclick={() => openResetPassword(user)}>
                    <KeyRound class="mr-2 size-4" />
                    Reset password
                </DropdownMenu.Item>
            {/if}
            {#if sessions > (isSelf ? 1 : 0)}
                <DropdownMenu.Item onclick={() => (revokeTarget = user)}>
                    <LogOut class="mr-2 size-4" />
                    Revoke sessions
                </DropdownMenu.Item>
            {/if}
            {#if !isSelf}
                <DropdownMenu.Separator />
                <DropdownMenu.Item variant="destructive" onclick={() => (deleteTarget = user)}>
                    <Trash2 class="mr-2 size-4" />
                    Delete user
                </DropdownMenu.Item>
            {/if}
        </DropdownMenu.Content>
    </DropdownMenu.Root>
{/snippet}

{#snippet roleControl(user: AuthUser)}
    {#if user.id === currentUserId}
        <Badge variant="default" class="capitalize">
            {user.role ?? "user"}
        </Badge>
    {:else}
        <Select.Root
            type="single"
            value={user.role ?? "user"}
            disabled={changingRoleId === user.id}
            onValueChange={(value) => changeRole(user, value)}>
            <Select.Trigger class="h-8 w-28 text-sm">
                {ROLE_OPTIONS.find((r) => r.value === (user.role ?? "user"))?.label ?? "User"}
            </Select.Trigger>
            <Select.Content>
                {#each ROLE_OPTIONS as opt (opt.value)}
                    <Select.Item value={opt.value} label={opt.label} />
                {/each}
            </Select.Content>
        </Select.Root>
    {/if}
{/snippet}

<div class="space-y-6">
    <!-- Summary KPI strip -->
    <div class="grid grid-cols-2 gap-4 sm:grid-cols-4">
        <div class="border-border/60 border-b py-3">
            <p class="text-muted-foreground text-xs font-medium">Total Users</p>
            <p class="mt-1 text-2xl font-semibold tabular-nums">{counts.total}</p>
        </div>
        <div class="border-border/60 border-b py-3">
            <p class="text-muted-foreground text-xs font-medium">Admins</p>
            <p class="mt-1 text-2xl font-semibold tabular-nums">{counts.admins}</p>
        </div>
        <div class="border-border/60 border-b py-3">
            <p class="text-muted-foreground text-xs font-medium">Managers</p>
            <p class="mt-1 text-2xl font-semibold tabular-nums">{counts.managers}</p>
        </div>
        <div class="border-border/60 border-b py-3">
            <p class="text-muted-foreground text-xs font-medium">Users</p>
            <p class="mt-1 text-2xl font-semibold tabular-nums">{counts.regular}</p>
        </div>
    </div>

    <!-- Toolbar -->
    <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div class="flex flex-1 flex-wrap items-center gap-2">
            <div class="relative min-w-48 flex-1 sm:max-w-xs">
                <Search
                    class="text-muted-foreground pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2" />
                <Input
                    type="search"
                    bind:value={searchQuery}
                    placeholder="Search username or email…"
                    aria-label="Search users"
                    class="pl-9" />
            </div>
            <Select.Root type="single" bind:value={roleFilter}>
                <Select.Trigger class="w-36" aria-label="Filter by role">
                    {ROLE_FILTER_OPTIONS.find((r) => r.value === roleFilter)?.label ?? "All roles"}
                </Select.Trigger>
                <Select.Content>
                    {#each ROLE_FILTER_OPTIONS as opt (opt.value)}
                        <Select.Item value={opt.value} label={opt.label} />
                    {/each}
                </Select.Content>
            </Select.Root>
        </div>

        <Button size="sm" class="w-full sm:w-auto" onclick={() => (createOpen = true)}>
            <UserPlus class="mr-2 size-4" />
            Create User
        </Button>
    </div>

    {#if filteredUsers.length === 0}
        <div
            class="border-border text-muted-foreground rounded-lg border border-dashed p-8 text-center text-sm">
            {users.length === 0 ? "No users found." : "No users match the current filter."}
        </div>
    {:else}
        <!-- Desktop Table -->
        <div class="border-border hidden overflow-x-auto rounded-lg border md:block">
            <Table.Root>
                <Table.Header>
                    <Table.Row>
                        <Table.Head>User</Table.Head>
                        <Table.Head>Role</Table.Head>
                        <Table.Head>Auth Methods</Table.Head>
                        <Table.Head>Sessions</Table.Head>
                        <Table.Head>Created</Table.Head>
                        <Table.Head class="w-12 text-right">
                            <span class="sr-only">Actions</span>
                        </Table.Head>
                    </Table.Row>
                </Table.Header>
                <Table.Body>
                    {#each filteredUsers as user (user.id)}
                        {@const name = user.display_username ?? user.username ?? "Unknown"}
                        {@const badges = providerBadges(user)}
                        {@const sessions = user.active_sessions ?? 0}
                        <Table.Row>
                            <Table.Cell>
                                <div class="flex items-center gap-3">
                                    <Avatar.Root class="size-8 shrink-0">
                                        {#if user.image}
                                            <Avatar.Image src={user.image} alt={name} />
                                        {/if}
                                        <Avatar.Fallback
                                            class="bg-primary text-primary-foreground text-xs">
                                            {getInitials(name)}
                                        </Avatar.Fallback>
                                    </Avatar.Root>
                                    <div class="min-w-0">
                                        <div class="flex items-center gap-1.5 font-medium">
                                            <span class="truncate">{name}</span>
                                            {#if user.id === currentUserId}
                                                <Badge variant="outline" class="text-[10px]">
                                                    you
                                                </Badge>
                                            {/if}
                                        </div>
                                        <div class="text-muted-foreground truncate text-xs">
                                            {user.email ?? ""}
                                        </div>
                                    </div>
                                </div>
                            </Table.Cell>
                            <Table.Cell>
                                {@render roleControl(user)}
                            </Table.Cell>
                            <Table.Cell>
                                <div class="flex flex-wrap gap-1">
                                    {#each badges as label (label)}
                                        <Badge variant="secondary" class="text-xs">{label}</Badge>
                                    {:else}
                                        <span class="text-muted-foreground text-xs">None</span>
                                    {/each}
                                </div>
                            </Table.Cell>
                            <Table.Cell class="text-muted-foreground text-sm tabular-nums">
                                {sessions > 0 ? `${sessions} active` : "None"}
                            </Table.Cell>
                            <Table.Cell class="text-muted-foreground text-sm">
                                {formatCreatedAt(user.created_at)}
                            </Table.Cell>
                            <Table.Cell class="text-right">
                                {@render userActionsMenu(user)}
                            </Table.Cell>
                        </Table.Row>
                    {/each}
                </Table.Body>
            </Table.Root>
        </div>

        <!-- Mobile Stacked Cards -->
        <div class="flex flex-col gap-3 md:hidden">
            {#each filteredUsers as user (user.id)}
                {@const name = user.display_username ?? user.username ?? "Unknown"}
                {@const badges = providerBadges(user)}
                {@const sessions = user.active_sessions ?? 0}
                <div class="border-border bg-card space-y-3 rounded-lg border p-4">
                    <div class="flex items-start justify-between gap-2">
                        <div class="flex min-w-0 items-center gap-3">
                            <Avatar.Root class="size-9 shrink-0">
                                {#if user.image}
                                    <Avatar.Image src={user.image} alt={name} />
                                {/if}
                                <Avatar.Fallback
                                    class="bg-primary text-primary-foreground text-xs">
                                    {getInitials(name)}
                                </Avatar.Fallback>
                            </Avatar.Root>
                            <div class="min-w-0">
                                <div class="flex items-center gap-1.5 font-medium">
                                    <span class="truncate">{name}</span>
                                    {#if user.id === currentUserId}
                                        <Badge variant="outline" class="text-[10px]">you</Badge>
                                    {/if}
                                </div>
                                <p class="text-muted-foreground truncate text-xs">
                                    {user.email ?? ""}
                                </p>
                            </div>
                        </div>
                        <div class="flex shrink-0 items-center gap-1">
                            {@render roleControl(user)}
                            {@render userActionsMenu(user)}
                        </div>
                    </div>

                    <div class="flex flex-wrap items-center gap-1.5">
                        {#each badges as label (label)}
                            <Badge variant="secondary" class="text-xs">{label}</Badge>
                        {/each}
                    </div>

                    <div
                        class="text-muted-foreground border-border/60 flex items-center justify-between border-t pt-2 text-xs tabular-nums">
                        <span>{sessions > 0 ? `${sessions} active session${sessions === 1 ? "" : "s"}` : "No active sessions"}</span>
                        <span>Joined {formatCreatedAt(user.created_at)}</span>
                    </div>
                </div>
            {/each}
        </div>
    {/if}
</div>

<!-- Create User Dialog -->
<Dialog.Root
    bind:open={createOpen}
    onOpenChange={(isOpen) => {
        if (!isOpen) createErrors = {};
    }}>
    <Dialog.Content class="sm:max-w-lg">
        <Dialog.Header>
            <Dialog.Title>Create User</Dialog.Title>
            <Dialog.Description>
                Create a local credential account and choose their access role.
            </Dialog.Description>
        </Dialog.Header>
        <form
            id="create-user-dialog-form"
            novalidate
            onsubmit={handleCreateSubmit}
            class="space-y-4">
            <div class="grid gap-4 sm:grid-cols-2">
                <div class="space-y-2">
                    <Label for="create-username" class={createErrors.username && "text-destructive"}
                        >Username</Label>
                    <Input
                        id="create-username"
                        name="username"
                        placeholder="new_user"
                        aria-invalid={!!createErrors.username} />
                    {#if createErrors.username}
                        <p class="text-destructive text-xs font-medium">{createErrors.username}</p>
                    {/if}
                </div>
                <div class="space-y-2">
                    <Label for="create-email" class={createErrors.email && "text-destructive"}
                        >Email</Label>
                    <Input
                        id="create-email"
                        name="email"
                        type="email"
                        placeholder="user@example.com"
                        aria-invalid={!!createErrors.email} />
                    {#if createErrors.email}
                        <p class="text-destructive text-xs font-medium">{createErrors.email}</p>
                    {/if}
                </div>
            </div>
            <div class="grid gap-4 sm:grid-cols-2">
                <div class="space-y-2">
                    <Label for="create-password" class={createErrors.password && "text-destructive"}
                        >Password</Label>
                    <Input
                        id="create-password"
                        name="password"
                        type="password"
                        autocomplete="new-password"
                        aria-invalid={!!createErrors.password} />
                    {#if createErrors.password}
                        <p class="text-destructive text-xs font-medium">{createErrors.password}</p>
                    {/if}
                </div>
                <div class="space-y-2">
                    <Label
                        for="create-confirm"
                        class={createErrors.confirmPassword && "text-destructive"}
                        >Confirm Password</Label>
                    <Input
                        id="create-confirm"
                        name="confirmPassword"
                        type="password"
                        autocomplete="new-password"
                        aria-invalid={!!createErrors.confirmPassword} />
                    {#if createErrors.confirmPassword}
                        <p class="text-destructive text-xs font-medium">
                            {createErrors.confirmPassword}
                        </p>
                    {/if}
                </div>
            </div>
            <div class="space-y-2">
                <Label for="create-role">Role</Label>
                <input type="hidden" name="role" value={createRole} />
                <Select.Root type="single" bind:value={createRole}>
                    <Select.Trigger id="create-role" class="w-full sm:w-48">
                        {ROLE_OPTIONS.find((r) => r.value === createRole)?.label ?? "User"}
                    </Select.Trigger>
                    <Select.Content>
                        {#each ROLE_OPTIONS as opt (opt.value)}
                            <Select.Item value={opt.value} label={opt.label} />
                        {/each}
                    </Select.Content>
                </Select.Root>
                <p class="text-muted-foreground text-xs">
                    Managers can maintain the library. Admins can also access settings and users.
                </p>
            </div>
            <Dialog.Footer>
                <Button
                    type="button"
                    variant="outline"
                    disabled={createSubmitting}
                    onclick={() => (createOpen = false)}>
                    Cancel
                </Button>
                <Button type="submit" disabled={createSubmitting}>
                    {#if createSubmitting}
                        <LoaderCircle class="mr-2 size-4 animate-spin" />
                    {/if}
                    Create User
                </Button>
            </Dialog.Footer>
        </form>
    </Dialog.Content>
</Dialog.Root>

<!-- Edit User Dialog -->
<Dialog.Root
    open={editTarget !== null}
    onOpenChange={(isOpen) => {
        if (!isOpen && !editSubmitting) editTarget = null;
    }}>
    <Dialog.Content class="sm:max-w-md">
        <Dialog.Header>
            <Dialog.Title>Edit {userLabel(editTarget)}</Dialog.Title>
            <Dialog.Description>Update this user's username or email address.</Dialog.Description>
        </Dialog.Header>
        <form onsubmit={handleEditSubmit} class="space-y-4">
            <div class="space-y-2">
                <Label for="edit-username">Username</Label>
                <Input id="edit-username" bind:value={editUsername} required />
            </div>
            <div class="space-y-2">
                <Label for="edit-email">Email</Label>
                <Input id="edit-email" type="email" bind:value={editEmail} required />
            </div>
            <Dialog.Footer>
                <Button
                    type="button"
                    variant="outline"
                    disabled={editSubmitting}
                    onclick={() => (editTarget = null)}>
                    Cancel
                </Button>
                <Button type="submit" disabled={editSubmitting}>
                    {#if editSubmitting}
                        <LoaderCircle class="mr-2 size-4 animate-spin" />
                    {/if}
                    Save Changes
                </Button>
            </Dialog.Footer>
        </form>
    </Dialog.Content>
</Dialog.Root>

<!-- Reset Password Dialog -->
<Dialog.Root
    open={resetPwTarget !== null}
    onOpenChange={(isOpen) => {
        if (!isOpen && !resetPwSubmitting) resetPwTarget = null;
    }}>
    <Dialog.Content class="sm:max-w-md">
        <Dialog.Header>
            <Dialog.Title>Reset password for {userLabel(resetPwTarget)}</Dialog.Title>
            <Dialog.Description>
                Set a new password for this account. All of their active sessions will be signed out
                immediately.
            </Dialog.Description>
        </Dialog.Header>
        <form onsubmit={handleResetPasswordSubmit} class="space-y-4">
            <div class="space-y-2">
                <Label for="reset-new-pw">New Password</Label>
                <div class="relative">
                    <Input
                        id="reset-new-pw"
                        type={resetPwVisible ? "text" : "password"}
                        autocomplete="new-password"
                        bind:value={resetPwValue}
                        minlength={8}
                        required
                        class="pr-10" />
                    <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        aria-label={resetPwVisible ? "Hide password" : "Show password"}
                        class="absolute top-1/2 right-1 size-7 -translate-y-1/2"
                        onclick={() => (resetPwVisible = !resetPwVisible)}>
                        {#if resetPwVisible}
                            <EyeOff class="size-4" />
                        {:else}
                            <Eye class="size-4" />
                        {/if}
                    </Button>
                </div>
            </div>
            <div class="space-y-2">
                <Label for="reset-confirm-pw">Confirm Password</Label>
                <Input
                    id="reset-confirm-pw"
                    type={resetPwVisible ? "text" : "password"}
                    autocomplete="new-password"
                    bind:value={resetPwConfirm}
                    minlength={8}
                    required />
            </div>
            <Dialog.Footer>
                <Button
                    type="button"
                    variant="outline"
                    disabled={resetPwSubmitting}
                    onclick={() => (resetPwTarget = null)}>
                    Cancel
                </Button>
                <Button
                    type="submit"
                    disabled={resetPwSubmitting ||
                        resetPwValue.length < 8 ||
                        resetPwValue !== resetPwConfirm}>
                    {#if resetPwSubmitting}
                        <LoaderCircle class="mr-2 size-4 animate-spin" />
                    {/if}
                    Reset Password
                </Button>
            </Dialog.Footer>
        </form>
    </Dialog.Content>
</Dialog.Root>

<!-- Revoke Sessions Confirmation -->
<AlertDialog.Root
    open={revokeTarget !== null}
    onOpenChange={(isOpen) => {
        if (!isOpen && !revoking) revokeTarget = null;
    }}>
    <AlertDialog.Content>
        <AlertDialog.Header>
            <AlertDialog.Title>Revoke sessions for {userLabel(revokeTarget)}?</AlertDialog.Title>
            <AlertDialog.Description>
                {#if revokeTarget?.id === currentUserId}
                    This signs out every other device logged into your account. Your current session
                    will remain active.
                {:else}
                    This signs {userLabel(revokeTarget)} out of all active devices immediately. They will
                    need to sign in again.
                {/if}
            </AlertDialog.Description>
        </AlertDialog.Header>
        <AlertDialog.Footer>
            <AlertDialog.Cancel disabled={revoking}>Cancel</AlertDialog.Cancel>
            <AlertDialog.Action disabled={revoking} onclick={confirmRevokeSessions}>
                {#if revoking}
                    <LoaderCircle class="mr-2 size-4 animate-spin" />
                {/if}
                Revoke Sessions
            </AlertDialog.Action>
        </AlertDialog.Footer>
    </AlertDialog.Content>
</AlertDialog.Root>

<!-- Delete User Confirmation -->
<AlertDialog.Root
    open={deleteTarget !== null}
    onOpenChange={(isOpen) => {
        if (!isOpen && !deletingId) deleteTarget = null;
    }}>
    <AlertDialog.Content>
        <AlertDialog.Header>
            <AlertDialog.Title>Delete {userLabel(deleteTarget)}?</AlertDialog.Title>
            <AlertDialog.Description>
                This permanently removes the user account, its sessions, and its passkeys. Library
                content is untouched. This cannot be undone.
            </AlertDialog.Description>
        </AlertDialog.Header>
        <AlertDialog.Footer>
            <AlertDialog.Cancel disabled={!!deletingId}>Cancel</AlertDialog.Cancel>
            <AlertDialog.Action
                disabled={!!deletingId}
                class="bg-destructive text-destructive-foreground hover:bg-destructive/90"
                onclick={confirmDeleteUser}>
                {#if deletingId}
                    <LoaderCircle class="mr-2 size-4 animate-spin" />
                {/if}
                Delete User
            </AlertDialog.Action>
        </AlertDialog.Footer>
    </AlertDialog.Content>
</AlertDialog.Root>
