<script lang="ts">
	import { mode } from "mode-watcher";
	import { Toaster as Sonner, type ToasterProps as SonnerProps } from "svelte-sonner";
	import Loader2Icon from "@lucide/svelte/icons/loader-2";
	import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
	import OctagonXIcon from "@lucide/svelte/icons/octagon-x";
	import InfoIcon from "@lucide/svelte/icons/info";
	import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
	import { isMobile } from "#lib/stores/global.svelte.js";

	let { position, ...restProps }: SonnerProps = $props();

	const resolvedPosition = $derived(
		position ?? (isMobile.current ? "top-center" : "bottom-right")
	);
</script>

<Sonner
	theme={mode.current}
	position={resolvedPosition}
	class="toaster group"
	style="--normal-bg: color-mix(in oklab, var(--popover) 95%, transparent); --normal-text: var(--popover-foreground); --normal-border: var(--border);"
	toastOptions={{
		classes: {
			toast: "riven-toast",
			title: "riven-toast-title",
			description: "riven-toast-description"
		}
	}}
	{...restProps}
>
	{#snippet loadingIcon()}
		<Loader2Icon class="text-primary size-4 shrink-0 animate-spin" />
	{/snippet}
	{#snippet successIcon()}
		<CircleCheckIcon class="text-primary size-4 shrink-0" />
	{/snippet}
	{#snippet errorIcon()}
		<OctagonXIcon class="text-destructive size-4 shrink-0" />
	{/snippet}
	{#snippet infoIcon()}
		<InfoIcon class="text-primary size-4 shrink-0" />
	{/snippet}
	{#snippet warningIcon()}
		<TriangleAlertIcon class="size-4 shrink-0 text-amber-400" />
	{/snippet}
</Sonner>

<style>
	:global(.riven-toast) {
		position: relative;
		overflow: hidden;
		width: var(--width);
		box-sizing: border-box;
		border-radius: 0.875rem !important;
		border: 1px solid color-mix(in oklab, var(--border) 85%, transparent) !important;
		background: color-mix(in oklab, var(--popover) 94%, transparent) !important;
		color: var(--popover-foreground) !important;
		backdrop-filter: blur(20px);
		box-shadow: 0 18px 40px -12px rgb(0 0 0 / 0.55) !important;
		padding: 0.875rem 1rem !important;
	}

	:global(.riven-toast-clickable) {
		transition: border-color 150ms ease, background-color 150ms ease !important;
	}

	:global(.riven-toast-clickable:hover) {
		border-color: color-mix(in oklab, var(--primary) 55%, transparent) !important;
	}

	/* Option C: Signature luminous top hairline */
	:global(.riven-toast::before) {
		content: "";
		position: absolute;
		top: 0;
		left: 1.5rem;
		right: 1.5rem;
		height: 2px;
		pointer-events: none;
		background: linear-gradient(
			90deg,
			transparent,
			color-mix(in oklab, var(--primary) 90%, transparent),
			transparent
		);
	}

	:global(.riven-toast[data-type="error"]) {
		border-color: color-mix(in oklab, var(--destructive) 40%, transparent) !important;
	}

	:global(.riven-toast[data-type="error"]::before) {
		background: linear-gradient(
			90deg,
			transparent,
			color-mix(in oklab, var(--destructive) 95%, transparent),
			transparent
		);
	}

	:global(.riven-toast[data-type="warning"]) {
		border-color: rgb(245 158 11 / 0.38) !important;
	}

	:global(.riven-toast[data-type="warning"]::before) {
		background: linear-gradient(90deg, transparent, rgb(245 158 11 / 0.9), transparent);
	}

	:global(.riven-toast-title) {
		font-size: 0.875rem !important;
		font-weight: 600 !important;
		color: var(--foreground) !important;
	}

	:global(.riven-toast-description) {
		font-size: 0.75rem !important;
		color: var(--muted-foreground) !important;
	}
</style>
