<script lang="ts">
    import { onMount } from "svelte";
    import { gqlClient } from "#lib/graphql-client.js";
    import { relativeTime } from "#lib/helpers.js";
    import PageShell from "#lib/components/page-shell.svelte";
    import { Badge } from "#lib/components/ui/badge/index.js";
    import { Button } from "#lib/components/ui/button/index.js";
    import * as Dialog from "#lib/components/ui/dialog/index.js";
    import * as Table from "#lib/components/ui/table/index.js";
    import type { QueueJobState, QueueSummary } from "#lib/gql/schema.js";
    import {
        QUEUES_QUERY,
        QUEUE_JOBS_QUERY,
        type QueueJob,
        type QueueJobsResponse,
        type QueuesResponse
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

    const totalPages = $derived(Math.max(1, Math.ceil(total / PAGE_SIZE)));
    const selectedSummary = $derived(queues.find((q) => q.name === selected) ?? null);

    /** `riven:plugin-hook:riven.media-item.index.requested:tvdb` → "tvdb · media-item.index.requested" */
    function displayName(name: string) {
        const hook = name.match(/^riven:plugin-hook:(?:riven\.)?(.+):([^:]+)$/);
        if (hook) return `${hook[2]} · ${hook[1]}`;
        return name.replace(/^riven:/, "");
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
        } catch (e) {
            error = e instanceof Error ? e.message : "Failed to load queues";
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

    onMount(() => {
        loadQueues();
        const interval = window.setInterval(() => {
            loadQueues();
            loadJobs();
        }, REFRESH_MS);
        return () => window.clearInterval(interval);
    });
</script>

<svelte:head>
    <title>Queues - Riven</title>
</svelte:head>

<PageShell>
    <div class="flex flex-col gap-1">
        <h1 class="text-2xl font-semibold">Queues</h1>
        <p class="text-muted-foreground text-sm">
            Background jobs, read-only. Refreshes every {REFRESH_MS / 1000}s. Finished jobs are kept
            for a few hours, dead ones for a day.
        </p>
    </div>

    {#if error}
        <div class="bg-destructive/10 border-destructive/20 text-destructive rounded-lg border p-4 text-sm">
            {error}
        </div>
    {/if}

    <div class="grid gap-6 lg:grid-cols-[18rem_1fr]">
        <div class="flex flex-col gap-1.5">
            {#each queues as queue (queue.name)}
                <button
                    type="button"
                    onclick={() => pick(queue.name)}
                    class={[
                        "rounded-xl border px-3 py-2 text-left transition-colors",
                        queue.name === selected
                            ? "border-primary/40 bg-primary/10"
                            : "border-white/10 bg-white/5 hover:bg-white/10"
                    ]}>
                    <div class="truncate text-sm font-medium">{displayName(queue.name)}</div>
                    <div class="text-muted-foreground mt-1 flex flex-wrap gap-x-3 text-xs">
                        <span class={queue.running ? "text-sky-400" : ""}>{queue.running} running</span>
                        <span>{queue.pending} pending</span>
                        {#if queue.scheduled}<span>{queue.scheduled} scheduled</span>{/if}
                        {#if queue.dead}<span class="text-red-400">{queue.dead} dead</span>{/if}
                    </div>
                </button>
            {/each}
        </div>

        <div class="flex min-w-0 flex-col gap-4">
            {#if selectedSummary}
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

                <div class="overflow-x-auto rounded-xl border border-white/10">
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

<Dialog.Root open={openJob !== null} onOpenChange={(isOpen) => {
        if (!isOpen) openJob = null;
    }}>
    <Dialog.Content class="max-h-[85vh] overflow-y-auto sm:max-w-2xl">
        {#if openJob}
            <Dialog.Header>
                <Dialog.Title>{summarize(openJob.payload) || "Job"}</Dialog.Title>
                <Dialog.Description class="font-mono text-xs">
                    {openJob.queue} · {openJob.id}
                </Dialog.Description>
            </Dialog.Header>
            <dl class="grid grid-cols-[8rem_1fr] gap-x-4 gap-y-1.5 text-sm">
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
                    <dd class="font-mono text-xs">{openJob.lockedBy}</dd>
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
            {#if openJob.result}
                <div>
                    <p class="text-muted-foreground mb-1 text-xs uppercase">Result</p>
                    <pre
                        class="max-h-48 overflow-auto rounded-lg bg-black/30 p-3 font-mono text-xs break-all whitespace-pre-wrap">{openJob.result}</pre>
                </div>
            {/if}
            <div>
                <p class="text-muted-foreground mb-1 text-xs uppercase">Payload</p>
                <pre
                    class="max-h-72 overflow-auto rounded-lg bg-black/30 p-3 font-mono text-xs break-all whitespace-pre-wrap">{JSON.stringify(openJob.payload, null, 2)}</pre>
            </div>
        {/if}
    </Dialog.Content>
</Dialog.Root>
