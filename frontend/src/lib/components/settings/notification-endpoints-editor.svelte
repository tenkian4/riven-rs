<script lang="ts">
    import { Button } from "#lib/components/ui/button/index.js";
    import { Input } from "#lib/components/ui/input/index.js";
    import { Label } from "#lib/components/ui/label/index.js";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Textarea } from "#lib/components/ui/textarea/index.js";
    import * as Select from "#lib/components/ui/select/index.js";
    import * as Tooltip from "#lib/components/ui/tooltip/index.js";
    import Code from "@lucide/svelte/icons/code";
    import Lock from "@lucide/svelte/icons/lock";
    import Plus from "@lucide/svelte/icons/plus";
    import Trash2 from "@lucide/svelte/icons/trash-2";
    import Webhook from "@lucide/svelte/icons/webhook";

    interface Props {
        value: string;
        lockedByEnv?: string;
    }

    let { value = $bindable(""), lockedByEnv }: Props = $props();
    const isLocked = $derived(Boolean(lockedByEnv));

    type ProviderId = "discord" | "ntfy" | "pushbullet" | "json";

    interface ProviderSpec {
        id: ProviderId;
        name: string;
        syntax: string;
        example: string;
        placeholder: string;
        note: string;
    }

    const PROVIDERS: ProviderSpec[] = [
        {
            id: "discord",
            name: "Discord",
            syntax: "https://discord.com/api/webhooks/<id>/<token>  or  discord://<id>/<token>",
            example: "https://discord.com/api/webhooks/123456789012345678/AbCdEfGhIjKlMnOp",
            placeholder: "https://discord.com/api/webhooks/...",
            note: "Sends rich embeds automatically. Paste a Discord channel webhook URL directly or use Apprise discord:// notation."
        },
        {
            id: "ntfy",
            name: "ntfy (ntfy.sh / Self-hosted)",
            syntax: "ntfy://<topic>  |  ntfys://<host>/<topic>  |  ntfys://<token>@<host>/<topic>",
            example: "ntfys://ntfy.example.com/riven",
            placeholder: "ntfys://ntfy.example.com/riven",
            note: "Use ntfy://topic for public ntfy.sh, or ntfys:// (HTTPS) / ntfy:// (HTTP) for self-hosted servers. Supports user:pass@ or token@ auth."
        },
        {
            id: "pushbullet",
            name: "Pushbullet",
            syntax: "pbul://<access_token>",
            example: "pbul://o.AbCdEfGhIjKlMnOpQrStUvWxYz",
            placeholder: "pbul://<access_token>",
            note: "Find your Access Token in Pushbullet Account Settings. Broadcasts to all devices on the account (device/channel suffixes are rejected)."
        },
        {
            id: "json",
            name: "Generic JSON Webhook",
            syntax: "jsons://<host>/<path> (HTTPS)  or  json://<host>/<path> (HTTP)",
            example: "jsons://hooks.example.com/riven/notify",
            placeholder: "jsons://hooks.example.com/notify",
            note: "POSTs a JSON payload with title, body, and media metadata — works with Gotify, Home Assistant, n8n, or custom endpoints."
        }
    ];

    let selectedProvider = $state<ProviderId>("discord");
    let draftUrl = $state("");
    let showRaw = $state(false);

    const providerSpec = $derived(
        PROVIDERS.find((p) => p.id === selectedProvider) ?? PROVIDERS[0]
    );

    const endpoints = $derived(
        value
            .split(/[\n,]+/)
            .map((u) => u.trim())
            .filter(Boolean)
    );

    function detectProvider(url: string): string {
        const lower = url.toLowerCase();
        if (lower.startsWith("discord://") || lower.includes("discord.com/api/webhooks/")) {
            return "Discord";
        }
        if (lower.startsWith("ntfy://") || lower.startsWith("ntfys://")) {
            return "ntfy";
        }
        if (lower.startsWith("pbul://")) {
            return "Pushbullet";
        }
        if (lower.startsWith("json://") || lower.startsWith("jsons://")) {
            return "JSON";
        }
        return "Webhook";
    }

    /** Masks token-bearing segments so webhook credentials aren't exposed in full on screen. */
    function maskEndpoint(url: string): string {
        if (url.length <= 28) return url;
        return `${url.slice(0, 24)}…${url.slice(-6)}`;
    }

    function addEndpoint() {
        const trimmed = draftUrl.trim();
        if (!trimmed) return;
        const next = [...endpoints, trimmed];
        value = next.join(", ");
        draftUrl = "";
    }

    function removeEndpoint(index: number) {
        const next = endpoints.filter((_, i) => i !== index);
        value = next.join(", ");
    }
</script>

<div class="border-border/70 bg-card/40 space-y-4 rounded-xl border p-4 sm:p-5">
    <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-2">
            <Webhook class="text-primary size-4" />
            <Label class="text-sm font-semibold">Webhook Endpoints</Label>
            {#if lockedByEnv}
                <Tooltip.Provider delayDuration={150}>
                    <Tooltip.Root>
                        <Tooltip.Trigger
                            type="button"
                            class="border-border/70 bg-muted/70 text-muted-foreground hover:text-foreground inline-flex items-center justify-center rounded-md border p-1 transition-colors"
                            aria-label={`Locked by environment variable ${lockedByEnv}`}>
                            <Lock class="size-3 shrink-0" />
                        </Tooltip.Trigger>
                        <Tooltip.Content
                            side="top"
                            class="max-w-[min(26rem,calc(100vw-2rem))] flex-col items-start gap-1 px-3 py-2 text-xs leading-relaxed">
                            <p class="font-medium">Locked by container environment</p>
                            <p class="opacity-90">
                                Controlled by <code class="font-mono break-all">{lockedByEnv}</code>.
                                Remove or unset this environment variable to edit here.
                            </p>
                        </Tooltip.Content>
                    </Tooltip.Root>
                </Tooltip.Provider>
            {/if}
            <Badge variant="outline" class="font-mono text-[10px]">
                {endpoints.length} configured
            </Badge>
        </div>
        {#if !isLocked}
            <Button
                type="button"
                variant="ghost"
                size="sm"
                class="text-muted-foreground hover:text-foreground h-7 gap-1.5 text-xs"
                onclick={() => (showRaw = !showRaw)}>
                <Code class="size-3.5" />
                {showRaw ? "Guided builder" : "Edit raw"}
            </Button>
        {/if}
    </div>

    {#if showRaw}
        <div class="space-y-1.5">
            <Textarea
                bind:value
                rows={3}
                placeholder="https://discord.com/api/webhooks/..., ntfys://ntfy.example.com/riven"
                class="font-mono text-xs" />
            <p class="text-muted-foreground text-xs">
                Comma-separated Apprise-style webhook URLs.
            </p>
        </div>
    {:else}
        <!-- Configured Endpoints -->
        {#if endpoints.length > 0}
            <ul class="space-y-1.5">
                {#each endpoints as endpoint, idx (`${endpoint}-${idx}`)}
                    <li
                        class="border-border/60 bg-background/60 flex items-center justify-between gap-2 rounded-lg border px-3 py-2">
                        <div class="flex min-w-0 items-center gap-2">
                            <Badge variant="secondary" class="shrink-0 font-mono text-[10px]">
                                {detectProvider(endpoint)}
                            </Badge>
                            <span class="text-foreground/90 truncate font-mono text-xs" title={endpoint}>
                                {maskEndpoint(endpoint)}
                            </span>
                        </div>
                        {#if !isLocked}
                            <Button
                                type="button"
                                variant="ghost"
                                size="icon"
                                aria-label="Remove webhook endpoint"
                                class="text-muted-foreground hover:text-destructive size-7 shrink-0"
                                onclick={() => removeEndpoint(idx)}>
                                <Trash2 class="size-3.5" />
                            </Button>
                        {/if}
                    </li>
                {/each}
            </ul>
        {:else}
            <p class="text-muted-foreground text-xs">
                No webhook endpoints configured yet. Pick a provider below to add one.
            </p>
        {/if}

        {#if !isLocked}
        <!-- Provider Selector + Syntax Reference + Add Input -->
        <div class="border-border/60 bg-background/40 space-y-3 rounded-xl border p-3.5">
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-[200px_1fr]">
                <div class="space-y-1.5">
                    <span class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                        Provider
                    </span>
                    <Select.Root type="single" bind:value={selectedProvider}>
                        <Select.Trigger aria-label="Notification provider" class="h-9 w-full">
                            {providerSpec.name}
                        </Select.Trigger>
                        <Select.Content>
                            {#each PROVIDERS as provider (provider.id)}
                                <Select.Item value={provider.id} label={provider.name} />
                            {/each}
                        </Select.Content>
                    </Select.Root>
                </div>

                <div class="space-y-1.5">
                    <span class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                        Endpoint URL
                    </span>
                    <div class="flex gap-2">
                        <Input
                            type="text"
                            aria-label="Webhook endpoint URL"
                            bind:value={draftUrl}
                            placeholder={providerSpec.placeholder}
                            onkeydown={(e) => {
                                if (e.key === "Enter") {
                                    e.preventDefault();
                                    addEndpoint();
                                }
                            }}
                            class="h-9 flex-1 font-mono text-xs" />
                        <Button
                            type="button"
                            size="sm"
                            class="h-9 shrink-0 gap-1.5 px-3"
                            disabled={!draftUrl.trim()}
                            onclick={addEndpoint}>
                            <Plus class="size-3.5" />
                            Add
                        </Button>
                    </div>
                </div>
            </div>

            <!-- Syntax & Example Helper -->
            <div class="border-border/50 bg-card/60 space-y-1.5 rounded-lg border px-3 py-2.5 text-xs">
                <div class="flex flex-wrap items-baseline gap-2">
                    <span class="text-muted-foreground font-mono text-[10px] font-semibold tracking-wider uppercase">
                        Syntax:
                    </span>
                    <code class="text-primary font-mono text-[11px] break-all">
                        {providerSpec.syntax}
                    </code>
                </div>
                <div class="flex flex-wrap items-baseline gap-2">
                    <span class="text-muted-foreground font-mono text-[10px] font-semibold tracking-wider uppercase">
                        Example:
                    </span>
                    <code class="text-foreground/80 font-mono text-[11px] break-all">
                        {providerSpec.example}
                    </code>
                </div>
                <p class="text-muted-foreground pt-0.5 text-[11px] leading-relaxed">
                    {providerSpec.note}
                </p>
            </div>
        </div>
        {/if}
    {/if}
</div>
