<script lang="ts">
    import { tick } from "svelte";
    import { Switch } from "#lib/components/ui/switch/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import { Label } from "#lib/components/ui/label/index.js";
    import { Textarea } from "#lib/components/ui/textarea/index.js";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import GripVertical from "@lucide/svelte/icons/grip-vertical";
    import Mountain from "@lucide/svelte/icons/mountain";
    import RotateCcw from "@lucide/svelte/icons/rotate-ccw";
    import Sparkles from "@lucide/svelte/icons/sparkles";
    import { cn } from "#lib/utils.js";
    import {
        DEFAULT_TEMPLATES,
        getTemplateVariables,
        insertTokenAtSelection,
        renderNotificationTemplate,
        type NotificationTemplateKind
    } from "#lib/utils/notification-template.js";

    interface Props {
        kind: NotificationTemplateKind;
        useCustom: boolean;
        titleTemplate: string;
        bodyTemplate: string;
    }

    let {
        kind,
        useCustom = $bindable(false),
        titleTemplate = $bindable(""),
        bodyTemplate = $bindable("")
    }: Props = $props();

    const variables = $derived(getTemplateVariables(kind));
    const defaults = $derived(DEFAULT_TEMPLATES[kind]);

    type TargetField = "title" | "body";
    let activeField = $state<TargetField>("body");
    let dragOverField = $state<TargetField | null>(null);
    let draggingToken = $state<string | null>(null);

    let titleEl = $state<HTMLTextAreaElement | null>(null);
    let bodyEl = $state<HTMLTextAreaElement | null>(null);

    const effectiveTitle = $derived(
        useCustom && titleTemplate.trim().length > 0 ? titleTemplate : defaults.title
    );
    const effectiveBody = $derived(
        useCustom && bodyTemplate.trim().length > 0 ? bodyTemplate : defaults.body
    );

    const previewTitle = $derived(renderNotificationTemplate(effectiveTitle, kind));
    const previewBody = $derived(renderNotificationTemplate(effectiveBody, kind));

    async function insertToken(target: TargetField, token: string) {
        const el = target === "title" ? titleEl : bodyEl;
        const current = target === "title" ? titleTemplate : bodyTemplate;
        const start = el?.selectionStart ?? current.length;
        const end = el?.selectionEnd ?? current.length;
        const next = insertTokenAtSelection(current, token, start, end);

        if (target === "title") {
            titleTemplate = next.value;
        } else {
            bodyTemplate = next.value;
        }
        activeField = target;

        await tick();
        if (el) {
            el.focus();
            el.setSelectionRange(next.caret, next.caret);
        }
    }

    function handleDragStart(event: DragEvent, token: string) {
        draggingToken = token;
        event.dataTransfer?.setData("text/plain", token);
        if (event.dataTransfer) {
            event.dataTransfer.effectAllowed = "copy";
        }
    }

    function handleDragEnd() {
        draggingToken = null;
        dragOverField = null;
    }

    function handleDragOver(event: DragEvent, target: TargetField) {
        event.preventDefault();
        if (event.dataTransfer) {
            event.dataTransfer.dropEffect = "copy";
        }
        dragOverField = target;
    }

    function handleDragLeave(target: TargetField) {
        if (dragOverField === target) {
            dragOverField = null;
        }
    }

    function handleDrop(event: DragEvent, target: TargetField) {
        event.preventDefault();
        const token = event.dataTransfer?.getData("text/plain") || draggingToken;
        dragOverField = null;
        draggingToken = null;
        if (!token) return;
        void insertToken(target, token);
    }

    function loadStarter() {
        titleTemplate = defaults.title;
        bodyTemplate = defaults.body;
        useCustom = true;
    }
</script>

<div class="border-border/70 bg-card/40 space-y-5 rounded-xl border p-4 sm:p-5">
    <!-- Custom Template Toggle & Starter -->
    <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex items-center gap-3">
            <Switch
                id="use-custom-{kind.toLowerCase()}"
                checked={useCustom}
                onCheckedChange={(checked) => {
                    useCustom = checked;
                }} />
            <div class="space-y-0.5">
                <Label for="use-custom-{kind.toLowerCase()}" class="text-sm font-medium">
                    Use custom template
                </Label>
                <p class="text-muted-foreground text-xs">
                    Off uses the built-in layout; draft templates stay saved while off.
                </p>
            </div>
        </div>

        <Button
            type="button"
            variant="outline"
            size="sm"
            class="h-8 gap-1.5 text-xs"
            onclick={loadStarter}>
            <RotateCcw class="size-3.5" />
            Load starter
        </Button>
    </div>

    <!-- Draggable Variable Palette -->
    <div class="space-y-2">
        <div class="flex flex-wrap items-center justify-between gap-2">
            <span class="text-muted-foreground font-mono text-[11px] font-semibold tracking-wider uppercase">
                Template Fields
            </span>
            <span class="text-muted-foreground text-[11px]">
                Drag onto Title or Body · Tap to insert into <strong class="text-foreground">{activeField === "title" ? "Title" : "Body"}</strong>
            </span>
        </div>

        <div class="border-border/60 bg-background/50 flex flex-wrap gap-1.5 rounded-xl border p-2.5">
            {#each variables as variable (variable.key)}
                <button
                    type="button"
                    draggable="true"
                    ondragstart={(e) => handleDragStart(e, variable.token)}
                    ondragend={handleDragEnd}
                    onclick={() => insertToken(activeField, variable.token)}
                    title="{variable.label} — Example: {variable.example}"
                    class={cn(
                        "group border-border/70 bg-card/80 hover:border-primary/50 hover:bg-primary/10 inline-flex max-w-full cursor-grab items-center gap-1.5 rounded-lg border px-2 py-1 text-left transition-all active:cursor-grabbing",
                        draggingToken === variable.token && "border-primary bg-primary/15 scale-95 opacity-80"
                    )}>
                    <GripVertical class="text-muted-foreground/60 group-hover:text-primary size-3 shrink-0" />
                    <span class="text-primary font-mono text-[11px] font-semibold">
                        {variable.token}
                    </span>
                    <span class="text-muted-foreground max-w-28 truncate text-[11px]">
                        {variable.example}
                    </span>
                </button>
            {/each}
        </div>
    </div>

    <!-- Drop-Target Editors + Live Preview -->
    <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <!-- Template Inputs -->
        <div class="space-y-3.5">
            <div class="space-y-1.5">
                <div class="flex items-center justify-between">
                    <Label for="tpl-title-{kind.toLowerCase()}" class="text-xs font-semibold">
                        Title template
                    </Label>
                    {#if activeField === "title"}
                        <span class="text-primary font-mono text-[10px] uppercase">Insert target</span>
                    {/if}
                </div>
                <section
                    aria-label="Title template drop zone"
                    ondragover={(e) => handleDragOver(e, "title")}
                    ondragleave={() => handleDragLeave("title")}
                    ondrop={(e) => handleDrop(e, "title")}
                    class={cn(
                        "rounded-lg transition-all",
                        dragOverField === "title" && "ring-primary/50 bg-primary/5 ring-2"
                    )}>
                    <Textarea
                        id="tpl-title-{kind.toLowerCase()}"
                        bind:ref={titleEl}
                        bind:value={titleTemplate}
                        rows={2}
                        placeholder={defaults.title}
                        onfocus={() => (activeField = "title")}
                        class={cn(
                            "min-h-14 resize-y font-mono text-xs",
                            dragOverField === "title" && "border-primary"
                        )} />
                </section>
            </div>

            <div class="space-y-1.5">
                <div class="flex items-center justify-between">
                    <Label for="tpl-body-{kind.toLowerCase()}" class="text-xs font-semibold">
                        Body template
                    </Label>
                    {#if activeField === "body"}
                        <span class="text-primary font-mono text-[10px] uppercase">Insert target</span>
                    {/if}
                </div>
                <section
                    aria-label="Body template drop zone"
                    ondragover={(e) => handleDragOver(e, "body")}
                    ondragleave={() => handleDragLeave("body")}
                    ondrop={(e) => handleDrop(e, "body")}
                    class={cn(
                        "rounded-lg transition-all",
                        dragOverField === "body" && "ring-primary/50 bg-primary/5 ring-2"
                    )}>
                    <Textarea
                        id="tpl-body-{kind.toLowerCase()}"
                        bind:ref={bodyEl}
                        bind:value={bodyTemplate}
                        rows={4}
                        placeholder={defaults.body}
                        onfocus={() => (activeField = "body")}
                        class={cn(
                            "min-h-24 resize-y font-mono text-xs",
                            dragOverField === "body" && "border-primary"
                        )} />
                </section>
            </div>
        </div>

        <!-- Live Notification Preview -->
        <div class="flex flex-col space-y-1.5">
            <div class="flex items-center justify-between gap-2">
                <span class="flex items-center gap-1.5 text-xs font-semibold">
                    <Sparkles class="text-primary size-3.5" />
                    Live Preview
                </span>
                <Badge variant="outline" class="font-mono text-[10px]">
                    {useCustom ? "Custom template" : "Built-in default"}
                </Badge>
            </div>

            <div
                class="border-border/70 bg-background/70 flex flex-1 flex-col justify-between rounded-xl border p-4">
                <div class="space-y-3">
                    <!-- App header row -->
                    <div class="flex items-center gap-2">
                        <span
                            class="border-primary/40 bg-primary/15 text-primary flex size-6 items-center justify-center rounded-lg border">
                            <Mountain class="size-3.5" />
                        </span>
                        <span class="text-foreground text-xs font-semibold">Riven Media</span>
                        <span class="bg-primary/15 text-primary rounded px-1.5 py-0.5 font-mono text-[9px] font-bold uppercase">
                            APP
                        </span>
                        <span class="text-muted-foreground ml-auto font-mono text-[10px]">
                            Just now
                        </span>
                    </div>

                    <!-- Discord / Webhook style embed card -->
                    <div class="border-border/60 bg-card/80 relative overflow-hidden rounded-lg border p-3.5 pl-4">
                        <div
                            aria-hidden="true"
                            class="bg-primary absolute inset-y-0 left-0 w-1">
                        </div>
                        <p class="text-foreground text-sm leading-snug font-bold break-words">
                            {previewTitle}
                        </p>
                        <p class="text-muted-foreground mt-1.5 text-xs leading-relaxed whitespace-pre-wrap break-words">
                            {previewBody}
                        </p>
                    </div>
                </div>

                <p class="text-muted-foreground/80 mt-3 font-mono text-[10px]">
                    {#if !useCustom}
                        Toggle "Use custom template" on to apply your edits.
                    {:else}
                        Rendered with sample {kind === "MOVIE" ? "movie" : "episode"} metadata.
                    {/if}
                </p>
            </div>
        </div>
    </div>
</div>
