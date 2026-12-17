interface SpeedSample {
    bytes: number;
    atMs: number;
    mbps: number | null;
}

const MIN_DT_SECS = 0.5;
const STALL_TIMEOUT_MS = 15_000;
const EWMA_ALPHA = 0.6;

/**
 * Tracks smoothed download speed in Mbps from periodic `pinnedBytes` snapshots.
 * Returns `null` until at least one positive byte delta has been observed.
 */
export class PinSpeedTracker {
    private samples = new Map<number | string, SpeedSample>();

    observe(key: number | string, bytes: number, nowMs = Date.now()): number | null {
        const clamped = Math.max(0, bytes);
        const prev = this.samples.get(key);
        if (!prev || clamped < prev.bytes) {
            this.samples.set(key, { bytes: clamped, atMs: nowMs, mbps: null });
            return null;
        }
        const dtMs = nowMs - prev.atMs;
        if (clamped > prev.bytes && dtMs >= MIN_DT_SECS * 1000) {
            const dtSecs = dtMs / 1000;
            const instMbps = ((clamped - prev.bytes) * 8) / (dtSecs * 1_000_000);
            const smoothed =
                prev.mbps != null ? prev.mbps * (1 - EWMA_ALPHA) + instMbps * EWMA_ALPHA : instMbps;
            this.samples.set(key, { bytes: clamped, atMs: nowMs, mbps: smoothed });
            return smoothed;
        }
        if (clamped === prev.bytes && dtMs > STALL_TIMEOUT_MS && prev.mbps != null) {
            this.samples.set(key, { bytes: clamped, atMs: prev.atMs, mbps: null });
            return null;
        }
        return prev.mbps;
    }

    get(key: number | string): number | null {
        return this.samples.get(key)?.mbps ?? null;
    }

    prune(activeKeys: Set<number | string>): void {
        for (const key of this.samples.keys()) {
            if (!activeKeys.has(key)) {
                this.samples.delete(key);
            }
        }
    }

    clear(): void {
        this.samples.clear();
    }
}

export function formatPinSpeedMbps(mbps: number | null | undefined): string | null {
    if (mbps == null || !Number.isFinite(mbps) || mbps <= 0) return null;
    if (mbps < 10) return `${mbps.toFixed(1)} Mbps`;
    return `${Math.round(mbps)} Mbps`;
}

export function summarizePinError(raw: string | null | undefined): {
    summary: string;
    detail: string | null;
} {
    const trimmed = raw?.trim() ?? "";
    if (!trimmed) {
        return { summary: "Pin download failed", detail: null };
    }
    const lower = trimmed.toLowerCase();
    let summary: string;
    if (
        lower.includes("yenc") ||
        lower.includes("=yend") ||
        lower.includes("corrupt article") ||
        lower.includes("crc")
    ) {
        summary = "Corrupt Usenet article (bad upload)";
    } else if (
        lower.includes("article not found") ||
        lower.includes("missing on every provider") ||
        lower.includes("430")
    ) {
        summary = "Missing Usenet articles (incomplete release)";
    } else if (lower.includes("budget exceeded")) {
        summary = "Pin storage budget exceeded";
    } else if (lower.includes("free disk space") || lower.includes("safety floor")) {
        summary = "Insufficient free disk space";
    } else if (
        lower.includes("404") ||
        lower.includes("403") ||
        lower.includes("410") ||
        lower.includes("no stream url")
    ) {
        summary = "Debrid link unavailable";
    } else if (lower.includes("timed out") || lower.includes("timeout")) {
        summary = "Provider timed out";
    } else {
        const colonIdx = trimmed.indexOf(": ");
        summary = colonIdx > 0 ? trimmed.slice(0, colonIdx) : trimmed;
    }
    return {
        summary,
        detail: trimmed !== summary ? trimmed : null
    };
}
