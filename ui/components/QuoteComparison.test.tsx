import React from 'react';
import { render, screen, within } from '@testing-library/react';
import { QuoteComparison } from './QuoteComparison';

describe('QuoteComparison', () => {
  const quotes = [
    { id: 'q1', rate: 1.02, fee: 2, validUntil: 1700000000000 },
    { id: 'q2', rate: 0.98, fee: 1.5, validUntil: 1700000001000 },
  ];

  it('renders one row per quote', () => {
    render(<QuoteComparison quotes={quotes} />);

    expect(screen.getAllByRole('row')).toHaveLength(3);
  });

  it('highlights the best (lowest) rate', () => {
    render(<QuoteComparison quotes={quotes} />);

    const bestRate = screen.getByTestId('best-rate');
    expect(bestRate).toHaveAttribute('aria-label', 'Best rate');
    expect(within(bestRate).getByText('0.98')).toBeInTheDocument();
  });

  it('shows an empty state with no quotes', () => {
    render(<QuoteComparison quotes={[]} />);

    expect(screen.getByText('No quotes available')).toBeInTheDocument();
  });
});
