/**
 * Visual dot indicator classes for Riven media item states, paired with the
 * dark frosted glass pill in `status-badge.svelte`.
 */
const STATUS_DOT_CLASSES: Record<string, string> = {
	Completed: "bg-emerald-400 shadow-[0_0_8px_rgba(52,211,153,0.75)]",
	PartiallyCompleted: "bg-teal-400 shadow-[0_0_8px_rgba(45,212,191,0.7)]",
	Ongoing: "bg-primary shadow-[0_0_8px_color-mix(in_oklab,var(--primary)_70%,transparent)]",
	Scraped: "bg-sky-400 shadow-[0_0_8px_rgba(56,189,248,0.65)]",
	Indexed: "bg-blue-400 shadow-[0_0_8px_rgba(96,165,250,0.65)]",
	Unreleased: "bg-muted-foreground",
	Paused: "bg-muted-foreground",
	Failed: "bg-destructive shadow-[0_0_8px_color-mix(in_oklab,var(--destructive)_70%,transparent)]",
};

const DEFAULT_DOT_CLASS =
	"bg-primary shadow-[0_0_8px_color-mix(in_oklab,var(--primary)_60%,transparent)]";

export function statusDotClass(state: string): string {
	return STATUS_DOT_CLASSES[state] ?? DEFAULT_DOT_CLASS;
}
