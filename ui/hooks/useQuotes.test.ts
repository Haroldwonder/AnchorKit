import { renderHook, act } from '@testing-library/react';
import { useQuotes, Quote } from './useQuotes';

const makeQuote = (overrides: Partial<Quote> = {}): Quote => ({
  id: 'quote-1',
  baseAsset: 'USDC',
  quoteAsset: 'XLM',
  rate: 8.5,
  fee: 0.1,
  validUntil: Date.now() + 60_000,
  ...overrides,
});

describe('useQuotes', () => {
  beforeEach(() => {
    jest.useFakeTimers();
  });

  afterEach(() => {
    jest.runOnlyPendingTimers();
    jest.useRealTimers();
  });

  it('transitions from loading to data and filters out expired quotes', async () => {
    const now = Date.now();
    const validQuote = makeQuote({ id: 'valid-1', validUntil: now + 30_000 });
    const expiredQuote = makeQuote({ id: 'expired-1', validUntil: now - 1_000 });

    let resolveFetch!: (value: Quote[]) => void;
    const client = {
      fetchQuotes: jest.fn(
        () =>
          new Promise<Quote[]>((resolve) => {
            resolveFetch = resolve;
          }),
      ),
    };

    const { result, unmount } = renderHook(() =>
      useQuotes({
        baseAsset: 'USDC',
        quoteAsset: 'XLM',
        amount: 100,
        client,
      }),
    );

    expect(result.current.isLoading).toBe(true);
    expect(result.current.quotes).toEqual([]);
    expect(result.current.error).toBeNull();
    expect(client.fetchQuotes).toHaveBeenCalledWith({
      baseAsset: 'USDC',
      quoteAsset: 'XLM',
      amount: 100,
    });

    await act(async () => {
      resolveFetch([validQuote, expiredQuote]);
      await Promise.resolve();
    });

    expect(result.current.isLoading).toBe(false);
    expect(result.current.quotes).toEqual([validQuote]);
    expect(result.current.error).toBeNull();
    unmount();
  });

  it('sets error when fetchQuotes rejects with an Error', async () => {
    const client = {
      fetchQuotes: jest.fn().mockRejectedValue(new Error('Quote service unavailable')),
    };

    const { result, unmount } = renderHook(() =>
      useQuotes({
        baseAsset: 'USDC',
        quoteAsset: 'XLM',
        amount: 50,
        client,
      }),
    );

    await act(async () => {
      await Promise.resolve();
    });

    expect(result.current.isLoading).toBe(false);
    expect(result.current.quotes).toEqual([]);
    expect(result.current.error).toBeInstanceOf(Error);
    expect(result.current.error?.message).toBe('Quote service unavailable');
    unmount();
  });

  it('wraps non-Error rejections in an Error instance', async () => {
    const client = {
      fetchQuotes: jest.fn().mockRejectedValue('timeout'),
    };

    const { result, unmount } = renderHook(() =>
      useQuotes({
        baseAsset: 'USDC',
        quoteAsset: 'XLM',
        amount: 50,
        client,
      }),
    );

    await act(async () => {
      await Promise.resolve();
    });

    expect(result.current.error).toBeInstanceOf(Error);
    expect(result.current.error?.message).toBe('timeout');
    unmount();
  });

  it('refetches when baseAsset or quoteAsset changes', async () => {
    const now = Date.now();
    const firstQuote = makeQuote({ id: 'q-1', baseAsset: 'USDC', quoteAsset: 'XLM', validUntil: now + 60_000 });
    const secondQuote = makeQuote({ id: 'q-2', baseAsset: 'EURC', quoteAsset: 'XLM', validUntil: now + 60_000 });
    const thirdQuote = makeQuote({ id: 'q-3', baseAsset: 'EURC', quoteAsset: 'BTC', validUntil: now + 60_000 });

    const client = {
      fetchQuotes: jest
        .fn()
        .mockResolvedValueOnce([firstQuote])
        .mockResolvedValueOnce([secondQuote])
        .mockResolvedValueOnce([thirdQuote]),
    };

    const { result, rerender, unmount } = renderHook(
      ({ baseAsset, quoteAsset }: { baseAsset: string; quoteAsset: string }) =>
        useQuotes({ baseAsset, quoteAsset, amount: 100, client }),
      { initialProps: { baseAsset: 'USDC', quoteAsset: 'XLM' } },
    );

    await act(async () => {
      await Promise.resolve();
    });
    expect(result.current.quotes).toEqual([firstQuote]);

    rerender({ baseAsset: 'EURC', quoteAsset: 'XLM' });
    await act(async () => {
      await Promise.resolve();
    });
    expect(result.current.quotes).toEqual([secondQuote]);

    rerender({ baseAsset: 'EURC', quoteAsset: 'BTC' });
    await act(async () => {
      await Promise.resolve();
    });
    expect(result.current.quotes).toEqual([thirdQuote]);

    expect(client.fetchQuotes).toHaveBeenCalledTimes(3);
    expect(client.fetchQuotes).toHaveBeenNthCalledWith(1, {
      baseAsset: 'USDC',
      quoteAsset: 'XLM',
      amount: 100,
    });
    expect(client.fetchQuotes).toHaveBeenNthCalledWith(2, {
      baseAsset: 'EURC',
      quoteAsset: 'XLM',
      amount: 100,
    });
    expect(client.fetchQuotes).toHaveBeenNthCalledWith(3, {
      baseAsset: 'EURC',
      quoteAsset: 'BTC',
      amount: 100,
    });
    unmount();
  });

  it('refetches before quote expiry and clears timer on unmount', async () => {
    const now = Date.now();
    const expiringQuote = makeQuote({ id: 'q-exp', validUntil: now + 10_000 });
    const refreshedQuote = makeQuote({ id: 'q-new', validUntil: now + 60_000 });

    const client = {
      fetchQuotes: jest
        .fn()
        .mockResolvedValueOnce([expiringQuote])
        .mockResolvedValueOnce([refreshedQuote]),
    };

    const { result, unmount } = renderHook(() =>
      useQuotes({
        baseAsset: 'USDC',
        quoteAsset: 'XLM',
        amount: 100,
        client,
        refreshBufferMs: 5_000,
      }),
    );

    await act(async () => {
      await Promise.resolve();
    });
    expect(result.current.quotes).toEqual([expiringQuote]);
    expect(client.fetchQuotes).toHaveBeenCalledTimes(1);

    await act(async () => {
      jest.advanceTimersByTime(5_000);
      await Promise.resolve();
    });

    expect(client.fetchQuotes).toHaveBeenCalledTimes(2);
    expect(result.current.quotes).toEqual([refreshedQuote]);

    unmount();
    act(() => {
      jest.advanceTimersByTime(60_000);
    });
    expect(client.fetchQuotes).toHaveBeenCalledTimes(2);
  });
});
