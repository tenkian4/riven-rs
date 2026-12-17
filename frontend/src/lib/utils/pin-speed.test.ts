import assert from "node:assert/strict";
import test from "node:test";
import { formatPinSpeedMbps, PinSpeedTracker } from "./pin-speed.ts";

test("PinSpeedTracker computes smoothed Mbps across consecutive byte observations", () => {
    const tracker = new PinSpeedTracker();

    // First sample establishes baseline without inventing a speed
    assert.equal(tracker.observe(1, 100_000_000, 1000), null);

    // +50 MB in 4s = 100 Mbps
    const first = tracker.observe(1, 150_000_000, 5000);
    assert.ok(first != null);
    assert.ok(Math.abs(first - 100) < 0.01);

    // +100 MB in 4s = 200 Mbps -> EWMA (0.4*100 + 0.6*200 = 160 Mbps)
    const second = tracker.observe(1, 250_000_000, 9000);
    assert.ok(second != null);
    assert.ok(Math.abs(second - 160) < 0.01);

    // Unchanged bytes within stall window keeps last smoothed speed
    assert.equal(tracker.observe(1, 250_000_000, 12000), second);

    // Unchanged bytes past 15s clears stale speed
    assert.equal(tracker.observe(1, 250_000_000, 26000), null);
});

test("formatPinSpeedMbps formats fractional and integer Mbps cleanly", () => {
    assert.equal(formatPinSpeedMbps(null), null);
    assert.equal(formatPinSpeedMbps(0), null);
    assert.equal(formatPinSpeedMbps(4.56), "4.6 Mbps");
    assert.equal(formatPinSpeedMbps(142.4), "142 Mbps");
});
