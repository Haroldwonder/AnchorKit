import React from 'react';
import { render, screen, fireEvent } from '@testing-library/react';
import { TransactionTimeline, TxStatus } from './TransactionTimeline';

const baseProps = {
  type: 'deposit' as const,
  amount: '100',
  asset: 'USDC',
  events: [] as { status: TxStatus; txHash?: string; label?: string; description?: string }[],
  currentStatus: 'initiated' as TxStatus,
};

describe('TransactionTimeline', () => {
  it('renders deposit header correctly', () => {
    render(<TransactionTimeline {...baseProps} type="deposit" />);
    expect(screen.getByText('↓ Deposit')).toBeInTheDocument();
  });

  it('renders withdrawal header correctly', () => {
    render(<TransactionTimeline {...baseProps} type="withdrawal" />);
    expect(screen.getByText('↑ Withdrawal')).toBeInTheDocument();
  });

  it('renders status badge with correct color class', () => {
    render(
      <TransactionTimeline
        {...baseProps}
        currentStatus="completed"
        events={[{ status: 'completed' }]}
      />
    );
    const badges = screen.getAllByText('Completed');
    expect(badges.length).toBeGreaterThan(0);
    // Status badge uses the status color (inline style via CSS var)
    expect(badges[0]).toHaveStyle({ color: 'var(--ak-status-completed-color)' });
  });

  it('renders all TxStatus icons and labels', () => {
    const { rerender } = render(<TransactionTimeline {...baseProps} currentStatus="initiated" />);

    // Standard step labels (always rendered)
    expect(screen.getAllByText('Initiated').length).toBeGreaterThan(0);
    expect(screen.getAllByText('Action Required').length).toBeGreaterThan(0);
    expect(screen.getAllByText('Pending').length).toBeGreaterThan(0);
    expect(screen.getAllByText('Processing').length).toBeGreaterThan(0);
    expect(screen.getAllByText('Completed').length).toBeGreaterThan(0);

    // Icons for standard statuses (pending not active, so icon is shown)
    expect(screen.getAllByText('◎').length).toBeGreaterThan(0);
    expect(screen.getAllByText('⚠').length).toBeGreaterThan(0);
    expect(screen.getAllByText('◌').length).toBeGreaterThan(0);
    expect(screen.getAllByText('◈').length).toBeGreaterThan(0);
    expect(screen.getAllByText('✓').length).toBeGreaterThan(0);

    // Failed status
    rerender(
      <TransactionTimeline
        {...baseProps}
        currentStatus="failed"
        events={[{ status: 'failed' }]}
      />
    );
    expect(screen.getByText('Transaction Failed')).toBeInTheDocument();
    expect(screen.getAllByText('✕').length).toBeGreaterThan(0);

    // Refunded status
    rerender(
      <TransactionTimeline
        {...baseProps}
        currentStatus="refunded"
        events={[{ status: 'refunded' }]}
      />
    );
    expect(screen.getByText('Transaction Refunded')).toBeInTheDocument();
    expect(screen.getAllByText('↩').length).toBeGreaterThan(0);
  });

  it('shows txHash link when completed with txHash', () => {
    const txHash = 'abc123def456ghi789jkl';
    render(
      <TransactionTimeline
        {...baseProps}
        currentStatus="completed"
        events={[{ status: 'completed', txHash }]}
      />
    );
    const link = screen.getByRole('link');
    expect(link).toHaveAttribute('href', `https://stellar.expert/explorer/testnet/tx/${txHash}`);
    expect(link).toHaveTextContent('abc123de…hi789jkl');
  });

  it('shows Retry button on failed status and calls onRetry on click', () => {
    const onRetry = jest.fn();
    render(
      <TransactionTimeline
        {...baseProps}
        currentStatus="failed"
        events={[{ status: 'failed' }]}
        onRetry={onRetry}
        onClose={jest.fn()}
      />
    );
    const retry = screen.getByRole('button', { name: /retry/i });
    fireEvent.click(retry);
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it('shows Close button and calls onClose on click', () => {
    const onClose = jest.fn();
    render(
      <TransactionTimeline
        {...baseProps}
        currentStatus="failed"
        events={[{ status: 'failed' }]}
        onRetry={jest.fn()}
        onClose={onClose}
      />
    );
    const close = screen.getByRole('button', { name: 'Close' });
    fireEvent.click(close);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it('shows Done button on completed and calls onClose', () => {
    const onClose = jest.fn();
    render(
      <TransactionTimeline
        {...baseProps}
        currentStatus="completed"
        events={[{ status: 'completed' }]}
        onClose={onClose}
      />
    );
    const done = screen.getByRole('button', { name: 'Done' });
    fireEvent.click(done);
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
