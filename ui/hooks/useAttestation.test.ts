import { renderHook, act, waitFor } from '@testing-library/react';
import { useAttestation, Attestation } from './useAttestation';

const makeAttestation = (overrides: Partial<Attestation> = {}): Attestation => ({
  id: 'att-1',
  issuer: 'GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF',
  subject: 'GBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB',
  timestamp: 1710000000,
  payloadHash: 'a'.repeat(64),
  revoked: false,
  ...overrides,
});

describe('useAttestation', () => {
  it('transitions from loading to data on initial fetch', async () => {
    const attestation = makeAttestation();
    let resolveFetch!: (value: Attestation) => void;
    const client = {
      fetchAttestation: jest.fn(
        () =>
          new Promise<Attestation>((resolve) => {
            resolveFetch = resolve;
          }),
      ),
    };

    const { result } = renderHook(() => useAttestation('att-1', client));

    expect(result.current.isLoading).toBe(true);
    expect(result.current.attestation).toBeNull();
    expect(result.current.error).toBeNull();
    expect(client.fetchAttestation).toHaveBeenCalledWith('att-1');

    await act(async () => {
      resolveFetch(attestation);
    });

    await waitFor(() => {
      expect(result.current.isLoading).toBe(false);
    });
    expect(result.current.attestation).toEqual(attestation);
    expect(result.current.error).toBeNull();
  });

  it('sets error when fetchAttestation rejects with an Error', async () => {
    const client = {
      fetchAttestation: jest.fn().mockRejectedValue(new Error('Attestation not found')),
    };

    const { result } = renderHook(() => useAttestation('att-missing', client));

    await waitFor(() => {
      expect(result.current.isLoading).toBe(false);
    });

    expect(result.current.attestation).toBeNull();
    expect(result.current.error).toBeInstanceOf(Error);
    expect(result.current.error?.message).toBe('Attestation not found');
  });

  it('wraps non-Error rejections in an Error instance', async () => {
    const client = {
      fetchAttestation: jest.fn().mockRejectedValue('network failure'),
    };

    const { result } = renderHook(() => useAttestation('att-1', client));

    await waitFor(() => {
      expect(result.current.isLoading).toBe(false);
    });

    expect(result.current.error).toBeInstanceOf(Error);
    expect(result.current.error?.message).toBe('network failure');
  });

  it('refetches when the attestation ID changes', async () => {
    const first = makeAttestation({ id: 'att-1' });
    const second = makeAttestation({ id: 'att-2', revoked: true });
    const client = {
      fetchAttestation: jest
        .fn()
        .mockResolvedValueOnce(first)
        .mockResolvedValueOnce(second),
    };

    const { result, rerender } = renderHook(
      ({ id }: { id: string }) => useAttestation(id, client),
      { initialProps: { id: 'att-1' } },
    );

    await waitFor(() => {
      expect(result.current.attestation).toEqual(first);
    });

    rerender({ id: 'att-2' });

    await waitFor(() => {
      expect(result.current.attestation).toEqual(second);
    });

    expect(client.fetchAttestation).toHaveBeenCalledTimes(2);
    expect(client.fetchAttestation).toHaveBeenNthCalledWith(1, 'att-1');
    expect(client.fetchAttestation).toHaveBeenNthCalledWith(2, 'att-2');
  });

  it('supports manual refetch and clears prior error on success', async () => {
    const recovered = makeAttestation({ id: 'att-1' });
    const client = {
      fetchAttestation: jest
        .fn()
        .mockRejectedValueOnce(new Error('Temporary error'))
        .mockResolvedValueOnce(recovered),
    };

    const { result } = renderHook(() => useAttestation('att-1', client));

    await waitFor(() => {
      expect(result.current.error?.message).toBe('Temporary error');
    });

    act(() => {
      result.current.refetch();
    });

    await waitFor(() => {
      expect(result.current.isLoading).toBe(false);
      expect(result.current.attestation).toEqual(recovered);
    });

    expect(result.current.error).toBeNull();
    expect(client.fetchAttestation).toHaveBeenCalledTimes(2);
  });
});
