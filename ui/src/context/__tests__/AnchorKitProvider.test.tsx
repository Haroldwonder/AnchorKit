import React from 'react';
import { render, renderHook } from '@testing-library/react';

jest.mock(
  '@anchor-kit/sdk',
  () => ({
    Client: jest.fn(),
  }),
  { virtual: true },
);

import { Client } from '@anchor-kit/sdk';
import { AnchorKitProvider, useAnchorKitClient } from '../AnchorKitProvider';

const MockClient = Client as unknown as jest.Mock;

const config = {
  rpcUrl: 'https://rpc.example.com',
  contractId: 'CONTRACT_ID',
  networkPassphrase: 'Test SDF Network ; September 2015',
};

const wrapper = ({ children }: { children: React.ReactNode }) => (
  <AnchorKitProvider {...config}>{children}</AnchorKitProvider>
);

describe('AnchorKitProvider', () => {
  beforeEach(() => {
    MockClient.mockClear();
  });

  it('renders its children', () => {
    const { getByText } = render(
      <AnchorKitProvider {...config}>
        <span>child</span>
      </AnchorKitProvider>,
    );
    expect(getByText('child')).toBeTruthy();
  });

  it('provides a client built from the config to children', () => {
    const { result } = renderHook(() => useAnchorKitClient(), { wrapper });

    expect(MockClient).toHaveBeenCalledWith(config);
    expect(result.current).toBe(MockClient.mock.instances[0]);
  });

  it('reuses the same client across re-renders with unchanged config', () => {
    const { result, rerender } = renderHook(() => useAnchorKitClient(), { wrapper });
    const first = result.current;
    rerender();
    expect(result.current).toBe(first);
    expect(MockClient).toHaveBeenCalledTimes(1);
  });

  it('throws a helpful error when the hook is used outside the provider', () => {
    const spy = jest.spyOn(console, 'error').mockImplementation(() => {});
    expect(() => renderHook(() => useAnchorKitClient())).toThrow(
      'useAnchorKitClient must be used within an <AnchorKitProvider>',
    );
    spy.mockRestore();
  });
});
