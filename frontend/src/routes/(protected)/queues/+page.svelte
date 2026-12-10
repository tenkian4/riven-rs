<script lang="ts">
    import { onMount } from "svelte";
    import { gqlClient } from "#lib/graphql-client.js";
    import { relativeTime } from "#lib/helpers.js";
    import PageShell from "#lib/components/page-shell.svelte";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import * as Table from "#lib/components/ui/table/index.js";
    import { Switch } from "#lib/components/ui/switch/index.js";
    import { Label } from "#lib/components/ui/label/index.js";
    import ChevronRight from "@lucide/svelte/icons/chevron-right";
    import MoveDiagonal2 from "@lucide/svelte/icons/move-diagonal-2";
    import QueueThroughputCard from "#lib/components/dashboard/queue-throughput-card.svelte";
    import type {
        QueueJobState,
        QueueSummary,
        QueueThroughput,
        ThroughputWindow
    } from "#lib/gql/schema.js";
    import {
        QUEUES_QUERY,
        QUEUE_JOBS_QUERY,
        QUEUE_THROUGHPUT_QUERY,
        type QueueJob,
        type QueueJobsResponse,
        type QueuesResponse,
        type QueueThroughputResponse
    } from "./queries.js";

    const PAGE_SIZE = 25;
    const REFRESH_MS = 5000;

    const STATES: { value: QueueJobState; label: string; key: keyof QueueSummary }[] = [
        { value: "RUNNING", label: "Running", key: "running" },
        { value: "PENDING", label: "Pending", key: "pending" },
        { value: "SCHEDULED", label: "Scheduled", key: "scheduled" },
        { value: "DONE", label: "Done", key: "done" },
        { value: "DEAD", label: "Dead", key: "dead" }
    ];

    let queues = $state<QueueSummary[]>([]);
    let selected = $state<string | null>(null);
    let jobState = $state<QueueJobState>("RUNNING");
    let pageNumber = $state(1);
    let jobs = $state<QueueJob[]>([]);
    let total = $state(0);
    let error = $state<string | null>(null);
    let loadingJobs = $state(false);
    let openJob = $state<QueueJob | null>(null);
    let throughput = $state<QueueThroughput | null>(null);
    // The graph's timeframe is remembered in the browser, like the job dialog's size.
    const WINDOW_KEY = "riven.queues.throughputWindow";
    const WINDOWS: ThroughputWindow[] = ["HOUR", "DAY", "WEEK", "FORTNIGHT", "MONTH"];
    function loadWindow(): ThroughputWindow {
        if (typeof localStorage === "undefined") return "FORTNIGHT";
        const saved = localStorage.getItem(WINDOW_KEY);
        return WINDOWS.find((w) => w === saved) ?? "FORTNIGHT";
    }
    let throughputWindow = $state<ThroughputWindow>(loadWindow());
    $effect(() => {
        try {
            localStorage.setItem(WINDOW_KEY, throughputWindow);
        } catch {
            // Storage unavailable: the choice just won't persist.
        }
    });
    let showEmpty = $state(false);
    let paused = $state(false);
    let connected = $state(true);
    const expandedPlugins = $state<Record<string, boolean>>({});

    const totalPages = $derived(Math.max(1, Math.ceil(total / PAGE_SIZE)));
    const selectedSummary = $derived(queues.find((q) => q.name === selected) ?? null);

    const CORE_LABELS: Record<string, string> = {
        "riven:index": "Index item",
        "riven:scrape": "Scrape item",
        "riven:parse": "Parse scrape results",
        "riven:download": "Download item",
        "riven:rank-streams": "Rank streams",
        "riven:process-media-item": "Process media item"
    };

    /** `riven:plugin-hook:riven.media-item.index.requested:tvdb` → plugin "tvdb", hook "media-item.index.requested". */
    function parseQueue(name: string): { plugin: string | null; label: string } {
        const hook = name.match(/^riven:plugin-hook:(?:riven\.)?(.+):([^:]+)$/);
        if (hook) return { plugin: hook[2], label: hook[1] };
        return { plugin: null, label: CORE_LABELS[name] ?? name.replace(/^riven:/, "") };
    }

    const displayName = (name: string) => {
        const { plugin, label } = parseQueue(name);
        return plugin ? `${plugin} · ${label}` : label;
    };

    const isEmpty = (q: QueueSummary) =>
        !q.pending && !q.scheduled && !q.running && !q.done && !q.dead;

    const visibleQueues = $derived(showEmpty ? queues : queues.filter((q) => !isEmpty(q)));
    const coreQueues = $derived(visibleQueues.filter((q) => !parseQueue(q.name).plugin));
    const pluginGroups = $derived.by(() => {
        const groups = new Map<string, QueueSummary[]>();
        for (const q of visibleQueues) {
            const { plugin } = parseQueue(q.name);
            if (!plugin) continue;
            groups.set(plugin, [...(groups.get(plugin) ?? []), q]);
        }
        return [...groups.entries()]
            .sort(([a], [b]) => a.localeCompare(b))
            .map(([plugin, items]) => ({ plugin, items, totals: sum(items) }));
    });
    const totals = $derived(sum(queues));

    function sum(items: QueueSummary[]) {
        return items.reduce(
            (t, q) => ({
                running: t.running + q.running,
                pending: t.pending + q.pending,
                scheduled: t.scheduled + q.scheduled,
                done: t.done + q.done,
                dead: t.dead + q.dead
            }),
            { running: 0, pending: 0, scheduled: 0, done: 0, dead: 0 }
        );
    }

    /** The bits of a payload worth seeing at a glance, whatever queue it came from. */
    function summarize(payload: unknown): string {
        if (!payload || typeof payload !== "object") return "";
        const p = payload as Record<string, unknown>;
        const event = (p.event ?? {}) as Record<string, unknown>;
        const id = p.id ?? event.id;
        const parts = [
            id != null ? `#${id}` : null,
            (p.title ?? event.title) as string | undefined,
            (p.item_type ?? event.item_type) as string | undefined,
            p.step as string | undefined
        ].filter((part): part is string => Boolean(part));
        return parts.join(" · ");
    }

    function when(unixSeconds: number | null | undefined) {
        return unixSeconds ? relativeTime(unixSeconds * 1000) : "—";
    }

    /** Pretty-prints a JSON string for reading; anything that isn't JSON is shown as stored. */
    function pretty(raw: unknown): string {
        if (raw == null || raw === "") return "";
        try {
            return JSON.stringify(typeof raw === "string" ? JSON.parse(raw) : raw, null, 2);
        } catch {
            return String(raw);
        }
    }

    // Scrollbars are hidden app-wide; the JSON panes need visible ones.
    const SCROLL_PANE =
        "bg-muted/60 overflow-auto rounded-lg p-3 font-mono text-xs break-words whitespace-pre-wrap " +
        "[&::-webkit-scrollbar]:block [&::-webkit-scrollbar]:h-2 [&::-webkit-scrollbar]:w-2 " +
        "[&::-webkit-scrollbar-thumb]:bg-muted-foreground/30 [&::-webkit-scrollbar-thumb]:rounded-full " +
        "[&::-webkit-scrollbar-track]:bg-muted/20";

    // The job dialog is resizable; the size is remembered across openings.
    const SIZE_KEY = "riven.queues.jobDialogSize";
    const MIN_W = 360;
    const MIN_H = 320;
    const MARGIN = 32;
    let dialogSize = $state(loadDialogSize());

    function loadDialogSize() {
        const fallback = { w: 720, h: 640 };
        if (typeof localStorage === "undefined") return fallback;
        try {
            const saved = JSON.parse(localStorage.getItem(SIZE_KEY) ?? "null");
            if (saved && Number.isFinite(saved.w) && Number.isFinite(saved.h)) return saved;
        } catch {
            // Fall through to the default.
        }
        return fallback;
    }

    // Share of the pane area the Result gets; the Payload gets the rest. Dragged
    // from the grip between them, and remembered like the dialog size.
    const SPLIT_KEY = "riven.queues.jobDialogSplit";
    const SPLIT_DEFAULT = 2 / 3;
    const SPLIT_MIN = 0.15;
    const SPLIT_MAX = 0.85;
    let split = $state(loadSplit());
    let panes = $state<HTMLElement | null>(null);

    function loadSplit() {
        if (typeof localStorage === "undefined") return SPLIT_DEFAULT;
        const saved = Number(localStorage.getItem(SPLIT_KEY));
        return Number.isFinite(saved) && saved >= SPLIT_MIN && saved <= SPLIT_MAX
            ? saved
            : SPLIT_DEFAULT;
    }

    function saveSplit() {
        try {
            localStorage.setItem(SPLIT_KEY, String(split));
        } catch {
            // Storage unavailable: the split just won't persist.
        }
    }

    function startSplit(event: PointerEvent) {
        if (!panes) return;
        event.preventDefault();
        const grip = event.currentTarget as HTMLElement;
        grip.setPointerCapture(event.pointerId);
        const bounds = panes.getBoundingClientRect();

        const move = (e: PointerEvent) => {
            split = clamp((e.clientY - bounds.top) / bounds.height, SPLIT_MIN, SPLIT_MAX);
        };
        const end = () => {
            grip.removeEventListener("pointermove", move);
            grip.removeEventListener("pointerup", end);
            grip.removeEventListener("pointercancel", end);
            saveSplit();
        };
        grip.addEventListener("pointermove", move);
        grip.addEventListener("pointerup", end);
        grip.addEventListener("pointercancel", end);
    }

    function splitKey(event: KeyboardEvent) {
        const step = event.shiftKey ? 0.15 : 0.05;
        if (event.key === "ArrowUp") split = clamp(split - step, SPLIT_MIN, SPLIT_MAX);
        else if (event.key === "ArrowDown") split = clamp(split + step, SPLIT_MIN, SPLIT_MAX);
        else if (event.key === "Home") split = SPLIT_MIN;
        else if (event.key === "End") split = SPLIT_MAX;
        else return;
        event.preventDefault();
        saveSplit();
    }

    function resetSplit() {
        split = SPLIT_DEFAULT;
        saveSplit();
    }

    const clamp = (value: number, min: number, max: number) =>
        Math.min(Math.max(value, min), Math.max(min, max));

    /**
     * The dialog is centred, so it grows by half the drag distance on each side:
     * doubling the pointer's travel keeps the corner handle under the cursor.
     */
    function startResize(event: PointerEvent) {
        event.preventDefault();
        const handle = event.currentTarget as HTMLElement;
        handle.setPointerCapture(event.pointerId);
        const startX = event.clientX;
        const startY = event.clientY;
        const start = { ...dialogSize };

        const move = (e: PointerEvent) => {
            dialogSize = {
                w: clamp(start.w + 2 * (e.clientX - startX), MIN_W, window.innerWidth - MARGIN),
                h: clamp(start.h + 2 * (e.clientY - startY), MIN_H, window.innerHeight - MARGIN)
            };
        };
        const end = () => {
            handle.removeEventListener("pointermove", move);
            handle.removeEventListener("pointerup", end);
            handle.removeEventListener("pointercancel", end);
            try {
                localStorage.setItem(SIZE_KEY, JSON.stringify(dialogSize));
            } catch {
                // Storage unavailable: the size just won't persist.
            }
        };
        handle.addEventListener("pointermove", move);
        handle.addEventListener("pointerup", end);
        handle.addEventListener("pointercancel", end);
    }

    function resultText(job: QueueJob) {
        if (!job.result) return "";
        try {
            const parsed = JSON.parse(job.result);
            if (parsed && typeof parsed === "object" && "Ok" in parsed) return "Ok";
            if (parsed && typeof parsed === "object" && "Err" in parsed)
                return String((parsed as { Err: unknown }).Err);
        } catch {
            // Not JSON: show it as stored.
        }
        return job.result;
    }

    async function loadQueues() {
        try {
            const data = await gqlClient<QueuesResponse>(QUEUES_QUERY);
            queues = data.queues;
            if (!selected && queues.length) selected = queues[0].name;
            error = null;
            connected = true;
        } catch (e) {
            error = e instanceof Error ? e.message : "Failed to load queues";
            connected = false;
        }
    }

    async function loadThroughput() {
        try {
            const data = await gqlClient<QueueThroughputResponse>(QUEUE_THROUGHPUT_QUERY, {
                window: throughputWindow
            });
            throughput = data.queueThroughput;
        } catch (e) {
            error = e instanceof Error ? e.message : "Failed to load throughput";
        }
    }

    async function loadJobs() {
        if (!selected) return;
        loadingJobs = true;
        try {
            const data = await gqlClient<QueueJobsResponse>(QUEUE_JOBS_QUERY, {
                queue: selected,
                state: jobState,
                page: pageNumber,
                pageSize: PAGE_SIZE
            });
            jobs = data.queueJobs.jobs;
            total = data.queueJobs.total;
            // The queue shrank under us (jobs finished): step back to a page that exists.
            if (pageNumber > 1 && !jobs.length && total > 0) pageNumber = totalPages;
            error = null;
        } catch (e) {
            error = e instanceof Error ? e.message : "Failed to load jobs";
        } finally {
            loadingJobs = false;
        }
    }

    function pick(name: string) {
        selected = name;
        pageNumber = 1;
    }

    // Reload the job list whenever the queue, state or page changes.
    $effect(() => {
        void selected;
        void jobState;
        void pageNumber;
        loadJobs();
    });

    $effect(() => {
        void throughputWindow;
        loadThroughput();
    });

    onMount(() => {
        loadQueues();
        const interval = window.setInterval(() => {
            if (paused) return;
            loadQueues();
            loadJobs();
            loadThroughput();
        }, REFRESH_MS);
        return () => window.clearInterval(interval);
    });
</script>

<svelte:head>
    <title>Queues - Riven</title>
</svelte:head>

<PageShell width="standard">
    <header class="border-border/60 flex flex-wrap items-start justify-between gap-3 border-b pb-5">
        <div class="flex flex-col gap-1">
            <h1 class="text-3xl font-bold tracking-tight">Queues</h1>
            <p class="text-muted-foreground text-sm">
                Background jobs that request, scrape, download and post-process your media. Read-only.
            </p>
        </div>
        <div class="flex items-center gap-3 text-sm">
            <span class="flex items-center gap-2">
                <span
                    class={[
                        "size-2 rounded-full",
                        !connected ? "bg-red-500" : paused ? "bg-yellow-500" : "bg-emerald-500"
                    ]}></span>
                <span class="text-muted-foreground">
                    {!connected ? "Disconnected" : paused ? "Paused" : "Connected"}
                </span>
            </span>
            <Button size="sm" variant="outline" onclick={() => (paused = !paused)}>
                {paused ? "Resume updates" : "Pause updates"}
            </Button>
        </div>
    </header>

    {#if error}
        <div class="bg-destructive/10 border-destructive/20 text-destructive rounded-lg border p-4 text-sm">
            {error}
        </div>
    {/if}

    <QueueThroughputCard {throughput} bind:window={throughputWindow} />

    <div class="grid grid-cols-2 gap-6 md:grid-cols-4">
        {#each [{ label: "Active", value: totals.running, tone: "" }, { label: "Waiting", value: totals.pending, tone: "" }, { label: "Scheduled", value: totals.scheduled, tone: "" }, { label: "Failed", value: totals.dead, tone: totals.dead ? "text-yellow-400" : "" }] as tile (tile.label)}
            <div class="border-border border-b pb-3">
                <div class="text-sm font-medium">{tile.label}</div>
                <div class={["mt-2 text-3xl font-semibold", tile.tone]}>{tile.value.toLocaleString()}</div>
            </div>
        {/each}
    </div>

    <section class="flex flex-col gap-3">
        <div class="flex items-center justify-between">
            <h2 class="text-lg font-semibold">All queues</h2>
            <span class="text-muted-foreground text-sm">{queues.length} queues</span>
        </div>
        <div class="flex items-center gap-2 text-sm">
            <Switch id="show-empty-queues" bind:checked={showEmpty} />
            <Label for="show-empty-queues" class="font-normal">Show empty queues</Label>
        </div>

        {#snippet counts(c: { running: number; pending: number; scheduled: number; done: number; dead: number })}
            <Table.Cell class="text-right tabular-nums">{c.running}</Table.Cell>
            <Table.Cell class="text-right tabular-nums">{c.pending}</Table.Cell>
            <Table.Cell class="text-right tabular-nums">{c.scheduled}</Table.Cell>
            <Table.Cell class="text-right tabular-nums">{c.done}</Table.Cell>
            <Table.Cell class={["text-right tabular-nums", c.dead ? "text-red-400" : ""]}>{c.dead}</Table.Cell>
        {/snippet}

        {#snippet queueRow(queue: QueueSummary, label: string, indent: boolean)}
            <Table.Row
                class={["cursor-pointer", queue.name === selected ? "bg-primary/10" : ""]}
                onclick={() => pick(queue.name)}>
                <Table.Cell class={indent ? "pl-10" : ""}>{label}</Table.Cell>
                {@render counts(queue)}
            </Table.Row>
        {/snippet}

        <div class="border-border overflow-x-auto rounded-xl border">
            <Table.Root>
                <Table.Header>
                    <Table.Row>
                        <Table.Head>Queue</Table.Head>
                        <Table.Head class="text-right">Active</Table.Head>
                        <Table.Head class="text-right">Waiting</Table.Head>
                        <Table.Head class="text-right">Scheduled</Table.Head>
                        <Table.Head class="text-right">Done</Table.Head>
                        <Table.Head class="text-right">Failed</Table.Head>
                    </Table.Row>
                </Table.Header>
                <Table.Body>
                    {#if coreQueues.length}
                        <Table.Row class="bg-muted/40 hover:bg-muted/40">
                            <Table.Cell colspan={6} class="text-muted-foreground text-xs uppercase">
                                Core · {coreQueues.length} queues
                            </Table.Cell>
                        </Table.Row>
                        {#each coreQueues as queue (queue.name)}
                            {@render queueRow(queue, parseQueue(queue.name).label, false)}
                        {/each}
                    {/if}
                    {#if pluginGroups.length}
                        <Table.Row class="bg-muted/40 hover:bg-muted/40">
                            <Table.Cell colspan={6} class="text-muted-foreground text-xs uppercase">
                                Plugins · {pluginGroups.length} plugins, {pluginGroups.reduce(
                                    (n, g) => n + g.items.length,
                                    0
                                )} queues
                            </Table.Cell>
                        </Table.Row>
                        {#each pluginGroups as group (group.plugin)}
                            <Table.Row
                                class="cursor-pointer"
                                onclick={() => (expandedPlugins[group.plugin] = !expandedPlugins[group.plugin])}>
                                <Table.Cell>
                                    <span class="flex items-center gap-2">
                                        <ChevronRight
                                            class={[
                                                "size-4 transition-transform",
                                                expandedPlugins[group.plugin] ? "rotate-90" : ""
                                            ]} />
                                        <span class="font-medium">{group.plugin}</span>
                                        <span class="text-muted-foreground text-xs"
                                            >{group.items.length}
                                            {group.items.length === 1 ? "queue" : "queues"}</span>
                                    </span>
                                </Table.Cell>
                                {@render counts(group.totals)}
                            </Table.Row>
                            {#if expandedPlugins[group.plugin]}
                                {#each group.items as queue (queue.name)}
                                    {@render queueRow(queue, parseQueue(queue.name).label, true)}
                                {/each}
                            {/if}
                        {/each}
                    {/if}
                    {#if !coreQueues.length && !pluginGroups.length}
                        <Table.Row>
                            <Table.Cell colspan={6} class="text-muted-foreground py-8 text-center text-sm">
                                No queues have any jobs. Turn on “Show empty queues” to list them all.
                            </Table.Cell>
                        </Table.Row>
                    {/if}
                </Table.Body>
            </Table.Root>
        </div>
    </section>

    <div class="flex flex-col gap-6">
        <div class="flex min-w-0 flex-col gap-4">
            {#if selectedSummary}
                <h2 class="text-lg font-semibold">Jobs · {displayName(selectedSummary.name)}</h2>
                <div class="flex flex-wrap items-center gap-2">
                    {#each STATES as option (option.value)}
                        <Button
                            size="sm"
                            variant={jobState === option.value ? "default" : "outline"}
                            onclick={() => {
                                jobState = option.value;
                                pageNumber = 1;
                            }}>
                            {option.label}
                            <Badge variant="outline" class="ml-1.5 h-4 px-1 text-[0.65rem]"
                                >{selectedSummary[option.key]}</Badge>
                        </Button>
                    {/each}
                    <span class="text-muted-foreground ml-auto text-xs">
                        {selectedSummary.workers}
                        {selectedSummary.workers === 1 ? "worker" : "workers"}
                    </span>
                </div>

                <div class="border-border overflow-x-auto rounded-xl border">
                    <Table.Root>
                        <Table.Header>
                            <Table.Row>
                                <Table.Head>Job</Table.Head>
                                <Table.Head>Attempts</Table.Head>
                                <Table.Head>
                                    {jobState === "SCHEDULED"
                                        ? "Runs"
                                        : jobState === "RUNNING"
                                          ? "Started"
                                          : jobState === "PENDING"
                                            ? ""
                                            : "Finished"}
                                </Table.Head>
                                <Table.Head>Result</Table.Head>
                            </Table.Row>
                        </Table.Header>
                        <Table.Body>
                            {#each jobs as job (job.id)}
                                <Table.Row class="cursor-pointer" onclick={() => (openJob = job)}>
                                    <Table.Cell class="max-w-[28rem]">
                                        <div class="truncate text-sm">
                                            {summarize(job.payload) || job.id}
                                        </div>
                                        <div class="text-muted-foreground truncate font-mono text-xs">
                                            {job.id}
                                        </div>
                                    </Table.Cell>
                                    <Table.Cell class="text-sm">
                                        {job.attempts ?? 0}{job.maxAttempts ? ` / ${job.maxAttempts}` : ""}
                                    </Table.Cell>
                                    <Table.Cell class="text-muted-foreground text-sm whitespace-nowrap">
                                        {#if jobState === "SCHEDULED"}{when(job.runAt)}
                                        {:else if jobState === "RUNNING"}{when(job.lockedAt)}
                                        {:else if jobState !== "PENDING"}{when(job.doneAt)}{/if}
                                    </Table.Cell>
                                    <Table.Cell
                                        class={[
                                            "max-w-[16rem] truncate text-sm",
                                            resultText(job) && resultText(job) !== "Ok"
                                                ? "text-red-400"
                                                : "text-muted-foreground"
                                        ]}>
                                        {resultText(job)}
                                    </Table.Cell>
                                </Table.Row>
                            {:else}
                                <Table.Row>
                                    <Table.Cell colspan={4} class="text-muted-foreground py-10 text-center text-sm">
                                        {loadingJobs ? "Loading…" : "No jobs in this state."}
                                    </Table.Cell>
                                </Table.Row>
                            {/each}
                        </Table.Body>
                    </Table.Root>
                </div>

                {#if total > PAGE_SIZE}
                    <div class="flex items-center justify-between text-sm">
                        <span class="text-muted-foreground">{total} jobs</span>
                        <div class="flex items-center gap-2">
                            <Button
                                size="sm"
                                variant="outline"
                                disabled={pageNumber <= 1}
                                onclick={() => (pageNumber -= 1)}>Previous</Button>
                            <span class="text-muted-foreground">{pageNumber} / {totalPages}</span>
                            <Button
                                size="sm"
                                variant="outline"
                                disabled={pageNumber >= totalPages}
                                onclick={() => (pageNumber += 1)}>Next</Button>
                        </div>
                    </div>
                {/if}
            {/if}
        </div>
    </div>
</PageShell>

<Dialog.Root
    open={openJob !== null}
    onOpenChange={(isOpen) => {
        if (!isOpen) openJob = null;
    }}>
    <Dialog.Content
        class="flex flex-col sm:max-w-none"
        style="width: {dialogSize.w}px; height: {dialogSize.h}px; max-width: calc(100vw - 2rem); max-height: calc(100vh - 2rem);">
        {#if openJob}
            <Dialog.Header class="shrink-0">
                <Dialog.Title>{summarize(openJob.payload) || "Job"}</Dialog.Title>
                <Dialog.Description class="font-mono text-xs break-all">
                    {openJob.queue} · {openJob.id}
                </Dialog.Description>
            </Dialog.Header>
            <dl class="grid shrink-0 grid-cols-[8rem_1fr] gap-x-4 gap-y-1.5 text-sm">
                <dt class="text-muted-foreground">State</dt>
                <dd>{openJob.state}</dd>
                <dt class="text-muted-foreground">Attempts</dt>
                <dd>{openJob.attempts ?? 0}{openJob.maxAttempts ? ` of ${openJob.maxAttempts}` : ""}</dd>
                {#if openJob.runAt}
                    <dt class="text-muted-foreground">Runs</dt>
                    <dd>{new Date(openJob.runAt * 1000).toLocaleString()}</dd>
                {/if}
                {#if openJob.lockedBy}
                    <dt class="text-muted-foreground">Worker</dt>
                    <dd class="font-mono text-xs break-all">{openJob.lockedBy}</dd>
                {/if}
                {#if openJob.lockedAt}
                    <dt class="text-muted-foreground">Started</dt>
                    <dd>{new Date(openJob.lockedAt * 1000).toLocaleString()}</dd>
                {/if}
                {#if openJob.doneAt}
                    <dt class="text-muted-foreground">Finished</dt>
                    <dd>{new Date(openJob.doneAt * 1000).toLocaleString()}</dd>
                {/if}
            </dl>
            <div bind:this={panes} class="flex min-h-0 flex-1 flex-col">
                {#if openJob.result}
                    <div class="flex min-h-0 flex-col gap-1" style="flex: {split} 1 0%">
                        <p class="text-muted-foreground shrink-0 text-xs uppercase">Result</p>
                        <pre class="{SCROLL_PANE} min-h-0 flex-1">{pretty(openJob.result)}</pre>
                    </div>
                    <button
                        type="button"
                        aria-label="Resize result and payload panes. Arrow keys adjust, double-click resets."
                        class="text-muted-foreground hover:text-foreground group my-0.5 flex h-3 shrink-0 cursor-row-resize touch-none items-center justify-center"
                        onpointerdown={startSplit}
                        onkeydown={splitKey}
                        ondblclick={resetSplit}>
                        <span
                            class="bg-border group-hover:bg-foreground/40 group-focus-visible:bg-foreground/60 h-1 w-12 rounded-full transition-colors"></span>
                    </button>
                {/if}
                <div
                    class="flex min-h-0 flex-col gap-1"
                    style="flex: {openJob.result ? 1 - split : 1} 1 0%">
                    <p class="text-muted-foreground shrink-0 text-xs uppercase">Payload</p>
                    <pre class="{SCROLL_PANE} min-h-0 flex-1">{pretty(openJob.payload)}</pre>
                </div>
            </div>
            <button
                type="button"
                aria-label="Resize dialog"
                class="text-muted-foreground hover:text-foreground absolute right-1 bottom-1 cursor-nwse-resize touch-none rounded p-0.5"
                onpointerdown={startResize}>
                <MoveDiagonal2 class="size-4" />
            </button>
        {/if}
    </Dialog.Content>
</Dialog.Root>
