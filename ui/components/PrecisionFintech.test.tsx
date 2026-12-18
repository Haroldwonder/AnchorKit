import React from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import PrecisionFintech from './PrecisionFintech';

describe('PrecisionFintech', () => {
  it('renders each top-level section', () => {
    render(<PrecisionFintech />);

    expect(screen.getByText('PORTFOLIO OVERVIEW — FEB 24, 2026')).toBeInTheDocument();
    expect(screen.getByText('Portfolio Return')).toBeInTheDocument();
    expect(screen.getByText('Positions')).toBeInTheDocument();
    expect(screen.getByText('QUICK EXECUTE')).toBeInTheDocument();
    expect(screen.getByText('ALLOCATION')).toBeInTheDocument();
    expect(screen.getByText('SYSTEM ALERTS')).toBeInTheDocument();
  });

  it('changes the active positions tab', () => {
    render(<PrecisionFintech />);

    const analytics = screen.getByRole('button', { name: 'analytics' });
    fireEvent.click(analytics);

    expect(analytics).toHaveClass('active');
  });

  it('changes chart range and quick trade controls', () => {
    render(<PrecisionFintech />);

    const oneWeek = screen.getByRole('button', { name: '1W' });
    fireEvent.click(oneWeek);
    expect(oneWeek).toHaveAttribute('aria-pressed', 'true');

    const sell = screen.getByRole('button', { name: 'SELL' });
    fireEvent.click(sell);
    expect(sell).toHaveAttribute('aria-pressed', 'true');
  });
});
