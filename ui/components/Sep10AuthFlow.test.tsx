import React from 'react';

jest.mock('../src/sep10Challenge', () => ({
  verifyChallenge: jest.fn(() => ({ valid: true })),
}));
import { act, fireEvent, render, screen } from '@testing-library/react';
import SEP10AuthFlow from './Sep10AuthFlow';

describe('Sep10AuthFlow', () => {
  afterEach(() => {
    jest.useRealTimers();
  });

  describe('Initial Idle State', () => {
    it('renders the authentication flow header', () => {
      render(<SEP10AuthFlow />);

      expect(screen.getByRole('heading', { name: /authentication\s*flow/i })).toBeInTheDocument();
      expect(screen.getByText('◈ Stellar · SEP-10')).toBeInTheDocument();
    });

    it('renders all four authentication steps', () => {
      render(<SEP10AuthFlow />);

      expect(screen.getAllByText('Connect Wallet').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Fetch Challenge').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Sign Challenge').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Token').length).toBeGreaterThan(0);
    });

    it('shows step numbers for all steps', () => {
      render(<SEP10AuthFlow />);

      expect(screen.getByText('STEP 1')).toBeInTheDocument();
      expect(screen.getByText('STEP 2')).toBeInTheDocument();
      expect(screen.getByText('STEP 3')).toBeInTheDocument();
      expect(screen.getByText('STEP 4')).toBeInTheDocument();
    });

    it('renders the domain input field', () => {
      render(<SEP10AuthFlow />);

      const input = screen.getByPlaceholderText('anchor.example.com');
      expect(input).toBeInTheDocument();
      expect(input).toHaveDisplayValue('testanchor.stellar.org');
    });

    it('does not show reset button in idle state', () => {
      render(<SEP10AuthFlow />);

      expect(screen.queryByRole('button', { name: /reset/i })).not.toBeInTheDocument();
    });

    it('shows connect wallet button in idle state', () => {
      render(<SEP10AuthFlow />);

      expect(screen.getByRole('button', { name: /connect wallet/i })).toBeInTheDocument();
    });
  });

  describe('Connect Wallet Step', () => {
    it('connects a wallet and advances to the challenge step', async () => {
      jest.useFakeTimers();
      render(<SEP10AuthFlow />);

      const connectButton = screen.getByRole('button', { name: /connect wallet/i });
      fireEvent.click(connectButton);

      await act(async () => {
        await jest.advanceTimersByTimeAsync(2500);
      });

      expect(screen.getByText('CONNECTED ACCOUNT')).toBeInTheDocument();
      expect(screen.getByRole('button', { name: /fetch challenge/i })).toBeInTheDocument();
      expect(screen.getByRole('button', { name: /reset/i })).toBeInTheDocument();
    });
  });
});
