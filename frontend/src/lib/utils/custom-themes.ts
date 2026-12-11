export type ThemeRadius = "0.25rem" | "0.5rem" | "0.75rem";
export type ThemeFont = "oxanium" | "sans" | "mono" | "serif";

export interface CustomTheme {
	key: string;
	name: string;
	bg: string;
	card: string;
	fg: string;
	primary: string;
	accent: string;
	border: string;
	radius: ThemeRadius;
	font: ThemeFont;
}

export const CUSTOM_THEMES_STORAGE_KEY = "riven:custom-themes";
export const CUSTOM_THEMES_STYLE_ID = "riven-custom-themes";

const HEX_RE = /^#[0-9a-fA-F]{6}$/;
const KEY_RE = /^custom-[a-z0-9-]{1,48}$/;
const ALLOWED_RADII: readonly ThemeRadius[] = ["0.25rem", "0.5rem", "0.75rem"];
const ALLOWED_FONTS: readonly ThemeFont[] = ["oxanium", "sans", "mono", "serif"];

export const THEME_FONT_STACKS: Record<ThemeFont, string> = {
	oxanium: '"Oxanium", ui-sans-serif, system-ui, sans-serif',
	sans: 'ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif',
	mono: '"JetBrains Mono", ui-monospace, SFMono-Regular, monospace',
	serif: '"Merriweather", ui-serif, Georgia, Cambria, serif',
};

export const DEFAULT_CUSTOM_PALETTE: Omit<CustomTheme, "key" | "name"> = {
	bg: "#11131a",
	card: "#191c26",
	fg: "#f4f4f6",
	primary: "#facc15",
	accent: "#22d3ee",
	border: "#2e3446",
	radius: "0.5rem",
	font: "oxanium",
};

export function sanitizeHex(value: unknown, fallback: string): string {
	if (typeof value === "string") {
		const trimmed = value.trim();
		if (HEX_RE.test(trimmed)) return trimmed.toLowerCase();
	}
	return fallback;
}

export function sanitizeRadius(value: unknown): ThemeRadius {
	if (
		typeof value === "string" &&
		(ALLOWED_RADII as readonly string[]).includes(value)
	) {
		return value as ThemeRadius;
	}
	return "0.5rem";
}

export function sanitizeFont(value: unknown): ThemeFont {
	if (
		typeof value === "string" &&
		(ALLOWED_FONTS as readonly string[]).includes(value)
	) {
		return value as ThemeFont;
	}
	return "oxanium";
}

export function makeCustomThemeKey(name: string, existingKeys: Iterable<string> = []): string {
	const slug = name
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, "-")
		.replace(/^-+|-+$/g, "")
		.slice(0, 36);
	const base = `custom-${slug || "theme"}`;
	const taken = new Set(existingKeys);
	if (!taken.has(base)) return base;
	let i = 2;
	while (taken.has(`${base}-${i}`)) i++;
	return `${base}-${i}`;
}

/**
 * Pick high-contrast foreground text (`#09090b` or `#fafafa`) for any `#rrggbb`
 * background using WCAG 2.x relative luminance.
 */
export function contrastForeground(hex: string): string {
	const safe = sanitizeHex(hex, "#11131a");
	const r = Number.parseInt(safe.slice(1, 3), 16) / 255;
	const g = Number.parseInt(safe.slice(3, 5), 16) / 255;
	const b = Number.parseInt(safe.slice(5, 7), 16) / 255;
	const lin = (c: number) =>
		c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
	const luminance = 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
	return luminance > 0.42 ? "#09090b" : "#fafafa";
}

export function sanitizeCustomTheme(raw: unknown): CustomTheme | null {
	if (!raw || typeof raw !== "object") return null;
	const obj = raw as Record<string, unknown>;
	if (typeof obj.key !== "string" || !KEY_RE.test(obj.key)) return null;
	const name =
		typeof obj.name === "string" && obj.name.trim().length > 0
			? obj.name.trim().slice(0, 40)
			: "Custom Theme";
	return {
		key: obj.key,
		name,
		bg: sanitizeHex(obj.bg, DEFAULT_CUSTOM_PALETTE.bg),
		card: sanitizeHex(obj.card, DEFAULT_CUSTOM_PALETTE.card),
		fg: sanitizeHex(obj.fg, DEFAULT_CUSTOM_PALETTE.fg),
		primary: sanitizeHex(obj.primary, DEFAULT_CUSTOM_PALETTE.primary),
		accent: sanitizeHex(obj.accent, DEFAULT_CUSTOM_PALETTE.accent),
		border: sanitizeHex(obj.border, DEFAULT_CUSTOM_PALETTE.border),
		radius: sanitizeRadius(obj.radius),
		font: sanitizeFont(obj.font),
	};
}

/**
 * Generate scoped `html[data-theme="custom-..."]` CSS custom properties for all
 * saved custom themes. Every interpolated token is strictly validated above.
 */
export function buildCustomThemeCss(themes: readonly CustomTheme[]): string {
	return themes
		.map((raw) => {
			const t = sanitizeCustomTheme(raw);
			if (!t) return "";
			const primaryFg = contrastForeground(t.primary);
			const accentFg = contrastForeground(t.accent);
			return `html[data-theme="${t.key}"] {
	--background: ${t.bg};
	--foreground: ${t.fg};
	--card: ${t.card};
	--card-foreground: ${t.fg};
	--popover: ${t.card};
	--popover-foreground: ${t.fg};
	--primary: ${t.primary};
	--primary-foreground: ${primaryFg};
	--secondary: color-mix(in oklab, ${t.accent} 22%, ${t.card});
	--secondary-foreground: ${t.fg};
	--muted: color-mix(in oklab, ${t.card} 75%, ${t.fg} 8%);
	--muted-foreground: color-mix(in oklab, ${t.fg} 64%, ${t.bg});
	--accent: color-mix(in oklab, ${t.accent} 28%, ${t.card});
	--accent-foreground: ${t.fg};
	--destructive: #ef4444;
	--destructive-foreground: #fafafa;
	--border: ${t.border};
	--input: ${t.border};
	--ring: ${t.primary};
	--chart-1: ${t.primary};
	--chart-2: ${t.accent};
	--chart-3: #ef4444;
	--chart-4: color-mix(in oklab, ${t.primary} 55%, ${t.accent});
	--chart-5: color-mix(in oklab, ${t.accent} 70%, ${t.fg});
	--sidebar: color-mix(in oklab, ${t.bg} 92%, #000000);
	--sidebar-foreground: ${t.fg};
	--sidebar-primary: ${t.primary};
	--sidebar-primary-foreground: ${primaryFg};
	--sidebar-accent: color-mix(in oklab, ${t.accent} 24%, ${t.card});
	--sidebar-accent-foreground: ${accentFg === "#09090b" ? t.fg : t.fg};
	--sidebar-border: ${t.border};
	--sidebar-ring: ${t.primary};
	--radius: ${t.radius};
	--radius-sm: calc(var(--radius) - 2px);
	--radius-md: var(--radius);
	--radius-lg: calc(var(--radius) + 2px);
	--radius-xl: calc(var(--radius) + 4px);
	--font-sans: ${THEME_FONT_STACKS[t.font]};
}`;
		})
		.filter(Boolean)
		.join("\n");
}

export function loadCustomThemes(): CustomTheme[] {
	if (typeof window === "undefined") return [];
	try {
		const raw = window.localStorage.getItem(CUSTOM_THEMES_STORAGE_KEY);
		if (!raw) return [];
		const parsed = JSON.parse(raw);
		if (!Array.isArray(parsed)) return [];
		return parsed
			.map((item) => sanitizeCustomTheme(item))
			.filter((t): t is CustomTheme => t !== null);
	} catch {
		return [];
	}
}

export function saveCustomThemes(themes: readonly CustomTheme[]): CustomTheme[] {
	const cleaned = themes
		.map((item) => sanitizeCustomTheme(item))
		.filter((t): t is CustomTheme => t !== null);
	if (typeof window !== "undefined") {
		try {
			window.localStorage.setItem(
				CUSTOM_THEMES_STORAGE_KEY,
				JSON.stringify(cleaned),
			);
		} catch {
			// Ignore storage errors in restricted contexts.
		}
		syncCustomThemeStylesheet(cleaned);
	}
	return cleaned;
}

export function syncCustomThemeStylesheet(
	themes: readonly CustomTheme[] = loadCustomThemes(),
): void {
	if (typeof document === "undefined") return;
	let el = document.getElementById(
		CUSTOM_THEMES_STYLE_ID,
	) as HTMLStyleElement | null;
	const css = buildCustomThemeCss(themes);
	if (!css) {
		el?.remove();
		return;
	}
	if (!el) {
		el = document.createElement("style");
		el.id = CUSTOM_THEMES_STYLE_ID;
		document.head.appendChild(el);
	}
	el.textContent = css;
}
