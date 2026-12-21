import { renderHook, act, waitFor } from '@testing-library/react';
import { useSep10Auth, Sep10AuthAdapters } from './useSep10Auth';

jest.mock('../src/sep10Challenge', () => ({
  verifyChallenge: jest.fn(),
}));

// ── Fixtures ──────────────────────────────────────────────────────────────────

const DOMAIN = 'testanchor.stellar.org';
const ADDRESS = 'G' + 'A'.repeat(55);
const CHALLENGE_XDR = 'AAAAAGL8HQv_challenge_base64==';
const SIGNED_XDR = 'AAAAAGL8HQv_signed_base64==';
const JWT = 'eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiJ0ZXN0In0.signature';

// ── Helpers ───────────────────────────────────────────────────────────────────

function makeAdapters(overrides?: Partial<Sep10AuthAdapters>): Sep10AuthAdapters {
  return {
    fetchChallenge: jest.fn().mockResolvedValue(CHALLENGE_XDR),
    signChallenge: jest.fn().mockResolvedValue(SIGNED_XDR),
    submitChallenge: jest.fn().mockResolvedValue(JWT),
    ...overrides,
  };
}

// ── Successful authentication ─────────────────────────────────────────────────

describe('useSep10Auth — successful authentication', () => {
  test('initial state: not authenticated, not loading, no error, no token', () => {
    const { result } = renderHook(() => useSep10Auth(DOMAIN, makeAdapters()));

    expect(result.current.token).toBeNull();
    expect(result.current.isAuthenticated).toBe(false);
    expect(result.current.isAuthenticating).toBe(false);
    expect(result.current.isLoading).toBe(false);
    expect(result.current.error).toBeNull();
  });

  test('authenticate() runs full flow: fetchChallenge → signChallenge → submitChallenge', async () => {
    const adapters = makeAdapters();
    const { result } = renderHook(() => useSep10Auth(DOMAIN, adapters));

    await act(async () => {
      await result.current.authenticate(ADDRESS);
    });

    expect(adapters.fetchChallenge).toHaveBeenCalledTimes(1);
    expect(adapters.fetchChallenge).toHaveBeenCalledWith(DOMAIN, ADDRESS);
    expect(adapters.signChallenge).toHaveBeenCalledTimes(1);
    expect(adapters.signChallenge).toHaveBeenCalledWith(CHALLENGE_XDR);
    expect(adapters.submitChallenge).toHaveBeenCalledTimes(1);
    expect(adapters.submitChallenge).toHaveBeenCalledWith(DOMAIN, SIGNED_XDR);
  });

  test('token is set after successful authenticate()', async () => {
    const { result } = renderHook(() => useSep10Auth(DOMAIN, makeAdapters()));

    await act(async () => {
      await result.current.authenticate(ADDRESS);
    });

    expect(result.current.token).toBe(JWT);
    expect(result.current.isAuthenticated).toBe(true);
    expect(result.current.error).toBeNull();
  });

  test('isAuthenticating is true during the flow, false after', async () => {
    let resolveChallenge!: (v: string) => void;
    const slowChallenge = new Promise<string>((resolve) => {
      resolveChallenge = resolve;
    });
    const adapters = makeAdapters({
      fetchChallenge: jest.fn().mockReturnValue(slowChallenge),
    });

    const { result } = renderHook(() => useSep10Auth(DOMAIN, adapters));

    let authPromise!: Promise<void>;
    act(() => {
      authPromise = result.current.authenticate(ADDRESS);
    });

    await waitFor(() => expect(result.current.isAuthenticating).toBe(true));

    await act(async () => {
      resolveChallenge(CHALLENGE_XDR);
      await authPromise;
    });

    await waitFor(() => expect(result.current.isAuthenticating).toBe(false));
    expect(result.current.token).toBe(JWT);
  });

  test('token persists in state after authenticate() resolves', async () => {
    const { result } = renderHook(() => useSep10Auth(DOMAIN, makeAdapters()));

    await act(async () => {
      await result.current.authenticate(ADDRESS);
    });

    expect(result.current.token).toBe(JWT);
    expect(result.current.isAuthenticated).toBe(true);
  });

  test('passes the correct domain from anchorDomain parameter', async () => {
    const adapters = makeAdapters();
    const { result } = renderHook(() => useSep10Auth('custom.anchor.com', adapters));

    await act(async () => {
      await result.current.authenticate(ADDRESS);
    });

    expect(adapters.fetchChallenge).toHaveBeenCalledWith('custom.anchor.com', ADDRESS);
    expect(adapters.submitChallenge).toHaveBeenCalledWith('custom.anchor.com', SIGNED_XDR);
  });

  test('uses the latest domain when anchorDomain changes between renders', async () => {
    const adapters = makeAdapters();
    const { result, rerender } = renderHook(
      ({ domain }: { domain: string }) => useSep10Auth(domain, adapters),
      { initialProps: { domain: 'old.anchor.com' } },
    );

    rerender({ domain: 'new.anchor.com' });

    await act(async () => {
      await result.current.authenticate(ADDRESS);
    });

    expect(adapters.fetchChallenge).toHaveBeenCalledWith('new.anchor.com', ADDRESS);
    expect(adapters.submitChallenge).toHaveBeenCalledWith('new.anchor.com', SIGNED_XDR);
  });
});
