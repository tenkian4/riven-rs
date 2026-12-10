<script lang="ts">
    import * as ButtonGroup from "#lib/components/ui/button-group/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { setPasswordSchema } from "#lib/schemas/auth.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import { Label } from "#lib/components/ui/label/index.js";
    import Eye from "@lucide/svelte/icons/eye";
    import EyeOff from "@lucide/svelte/icons/eye-off";
    import { toast } from "svelte-sonner";
    import LoaderCircle from "@lucide/svelte/icons/loader-circle";
    import KeyRound from "@lucide/svelte/icons/key-round";
    import { authClient } from "#lib/auth-client.js";
    import FormBase from "./form-base.svelte";
    import { validateForm } from "./validate";

    let { onset }: { onset?: () => void | Promise<void> } = $props();

    type PasswordFieldName = "newPassword" | "confirmNewPassword";

    let errors = $state<Record<string, string>>({});
    let submitting = $state(false);
    const passwordVisibility = $state({ newPassword: false, confirmNewPassword: false });

    async function onsubmit(event: SubmitEvent & { currentTarget: HTMLFormElement }) {
        event.preventDefault();
        const form = event.currentTarget;
        const result = validateForm(setPasswordSchema, form);
        errors = result.errors ?? {};
        if (!result.data) return;

        submitting = true;
        const { error } = await authClient.setPassword({ new_password: result.data.newPassword });
        submitting = false;

        if (error) {
            toast.error(error.message);
            return;
        }

        form.reset();
        toast.success("Password set. Your other sessions were signed out.");
        await onset?.();
    }
</script>

{#snippet passwordFormField(name: PasswordFieldName, title: string)}
    <div class="space-y-2">
        <Label for={name} class={errors[name] && "text-destructive"}>{title}</Label>
        <ButtonGroup.Root class="w-full">
            <Input
                id={name}
                {name}
                type={passwordVisibility[name] ? "text" : "password"}
                autocomplete="new-password"
                aria-invalid={!!errors[name]} />
            <Button
                type="button"
                onclick={() => (passwordVisibility[name] = !passwordVisibility[name])}
                variant="outline"
                size="icon"
                aria-label="toggle password visibility">
                {#if passwordVisibility[name]}
                    <EyeOff />
                {:else}
                    <Eye />
                {/if}
            </Button>
        </ButtonGroup.Root>
        {#if errors[name]}
            <p class="text-destructive text-sm font-medium">{errors[name]}</p>
        {/if}
    </div>
{/snippet}

<FormBase
    title="Set Password"
    description="This account signs in without a password. Set one to sign in with your username, and to confirm deleting the account. Your other sessions will be signed out."
    icon={KeyRound}>
    {#snippet content()}
        <form id="set-password-form" novalidate {onsubmit} class="space-y-4">
            {@render passwordFormField("newPassword", "New Password")}
            {@render passwordFormField("confirmNewPassword", "Confirm New Password")}
        </form>
    {/snippet}

    {#snippet footer()}
        <Button
            type="submit"
            form="set-password-form"
            variant="secondary"
            size="sm"
            disabled={submitting}>
            {#if submitting}
                <LoaderCircle class="mr-2 size-4 animate-spin" />
            {/if}
            Set Password
        </Button>
    {/snippet}
</FormBase>
