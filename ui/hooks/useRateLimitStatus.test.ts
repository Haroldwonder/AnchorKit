import { renderHook, act, waitFor } from '@testing-library/react';
import {
  useRateLimitStatus,
  clearRateLimitCache,
} from './useRateLimitStatus';
import type { RateLimitStatusRaw } from './contractClient';

// ── Constants ─────────────────────────────────────────────────────────────────

const ATTESTOR_A = 'GAFQKP7BFKHM3FGCXPZ3CIKWBEYK3KKFZM6RKWZD7M2BQTXTQNZQIZ';

const LEDGER_CLOSE_TIME_MS = 5_000;

// ── Helpers ───────────────────────────────────────────────────────────────────

function makeRaw(overrides: Partial<RateLimitStatusRaw> = {}): RateLimitStatusRaw {
  return {
    submissionCount: 3,
    maxSubmissions: 10,
    windowStartLedger: 1_000,
    windowLength: 100,
    currentLedger: 1_050, // 50 ledgers remain in the window
    ledgerTimestamp: Math.floor(Date.now() / 1_000),
    ...overrides,
  };
}

function mockGet(raw: RateLimitStatusRaw) {
  return jest.fn<Promise<RateLimitStatusRaw>, [string]>().mockResolvedValue(raw);
}

// ── Setup / teardown ──────────────────────────────────────────────────────────

beforeEach(() => {
  clearRateLimitCache();
  jest.clearAllMocks();
});

// ── Normal usage ──────────────────────────────────────────────────────────────

describe('useRateLimitStatus – normal usage', () => {
  it('returns status=null, loading=false, error=null on initial render', () => {
    const { result } = renderHook(() => useRateLimitStatus(null));

    expect(result.current.status).toBeNull();
    expect(result.current.loading).toBe(false);
    expect(result.current.error).toBeNull();
  });

  it('sets loading=true while the RPC call is in-flight', async () => {
    let resolveRaw!: (r: RateLimitStatusRaw) => void;
    const pending = new Promise<RateLimitStatusRaw>((r) => {
      resolveRaw = r;
    });
    const getStatus = jest.fn().mockReturnValue(pending);

    const { result } = renderHook(() =>
      useRateLimitStatus(ATTESTOR_A, { getStatus }),
    );

    await waitFor(() => expect(result.current.loading).toBe(true));
    expect(result.current.status).toBeNull();
    expect(result.current.error).toBeNull();

    await act(async () => {
      resolveRaw(makeRaw());
    });

    await waitFor(() => expect(result.current.loading).toBe(false));
  });

  it('populates status after a successful fetch', async () => {
    const raw = makeRaw({ submissionCount: 4, maxSubmissions: 10 });
    const { result } = renderHook(() =>
      useRateLimitStatus(ATTESTOR_A, { getStatus: mockGet(raw) }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());

    const { status } = result.current;
    expect(status!.used).toBe(4);
    expect(status!.limit).toBe(10);
    expect(status!.isThrottled).toBe(false);
    expect(result.current.loading).toBe(false);
    expect(result.current.error).toBeNull();
  });

  it('exposes windowResetsAt as a Date instance', async () => {
    const { result } = renderHook(() =>
      useRateLimitStatus(ATTESTOR_A, { getStatus: mockGet(makeRaw()) }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());
    expect(result.current.status!.windowResetsAt).toBeInstanceOf(Date);
  });

  it('computes windowResetsAt from ledger data', async () => {
    const nowSec = Math.floor(Date.now() / 1_000);
    // 50 ledgers remain → 50 × 5 s = 250 s from now
    const raw = makeRaw({
      windowStartLedger: 1_000,
      windowLength: 100,
      currentLedger: 1_050,
      ledgerTimestamp: nowSec,
    });

    const { result } = renderHook(() =>
      useRateLimitStatus(ATTESTOR_A, { getStatus: mockGet(raw) }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());

    const expected = nowSec * 1_000 + 50 * LEDGER_CLOSE_TIME_MS;
    expect(result.current.status!.windowResetsAt.getTime()).toBe(expected);
  });

  it('clamps windowResetsAt to the ledger timestamp when the window has already expired', async () => {
    const nowSec = Math.floor(Date.now() / 1_000);
    // Window expired 10 ledgers ago → ledgersUntilReset = max(0, -10) = 0
    const raw = makeRaw({
      windowStartLedger: 1_000,
      windowLength: 10,
      currentLedger: 1_020,
      ledgerTimestamp: nowSec,
    });

    const { result } = renderHook(() =>
      useRateLimitStatus(ATTESTOR_A, { getStatus: mockGet(raw) }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());
    expect(result.current.status!.windowResetsAt.getTime()).toBe(nowSec * 1_000);
  });

  it('calls getStatus with the attestor address', async () => {
    const getStatus = mockGet(makeRaw());
    renderHook(() => useRateLimitStatus(ATTESTOR_A, { getStatus }));

    await waitFor(() => expect(getStatus).toHaveBeenCalledWith(ATTESTOR_A));
  });
});

// ── Throttled state ───────────────────────────────────────────────────────────

describe('useRateLimitStatus – throttled state', () => {
  it('sets isThrottled=true when used === limit', async () => {
    const raw = makeRaw({ submissionCount: 10, maxSubmissions: 10 });
    const { result } = renderHook(() =>
      useRateLimitStatus(ATTESTOR_A, { getStatus: mockGet(raw) }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());
    expect(result.current.status!.isThrottled).toBe(true);
    expect(result.current.status!.used).toBe(10);
    expect(result.current.status!.limit).toBe(10);
  });

  it('sets isThrottled=true when used > limit (over-limit edge case)', async () => {
    const raw = makeRaw({ submissionCount: 12, maxSubmissions: 10 });
    const { result } = renderHook(() =>
      useRateLimitStatus(ATTESTOR_A, { getStatus: mockGet(raw) }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());
    expect(result.current.status!.isThrottled).toBe(true);
  });

  it('sets isThrottled=false when used < limit', async () => {
    const raw = makeRaw({ submissionCount: 9, maxSubmissions: 10 });
    const { result } = renderHook(() =>
      useRateLimitStatus(ATTESTOR_A, { getStatus: mockGet(raw) }),
    );

    await waitFor(() => expect(result.current.status).not.toBeNull());
    expect(result.current.status!.isThrottled).toBe(false);
  });
});
