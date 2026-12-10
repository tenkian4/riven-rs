<script lang="ts">
    import { Button } from "#lib/components/ui/button/index.js";

    interface Props {
        page: number;
        totalPages: number;
        summary: string;
        showControls?: boolean;
        onPageChange: (nextPage: number) => void;
    }

    let { page, totalPages, summary, showControls = totalPages > 1, onPageChange }: Props =
        $props();
</script>

<div class="flex flex-wrap items-center justify-between gap-2 text-sm">
    <span class="text-muted-foreground tabular-nums">{summary}</span>
    {#if showControls}
        <div class="flex items-center gap-2">
            <Button
                size="sm"
                variant="outline"
                disabled={page <= 1}
                onclick={() => onPageChange(page - 1)}>
                Previous
            </Button>
            <span class="text-muted-foreground tabular-nums">{page} / {totalPages}</span>
            <Button
                size="sm"
                variant="outline"
                disabled={page >= totalPages}
                onclick={() => onPageChange(page + 1)}>
                Next
            </Button>
        </div>
    {/if}
</div>
