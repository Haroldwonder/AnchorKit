import React from 'react';
import { render, screen } from '@testing-library/react';
import '@testing-library/jest-dom';
import { AnchorCapabilityCard, AnchorCapabilityCardProps, KYCLevel, OperationType } from './AnchorCapabilityCard';

// Mock data for testing
const mockAsset = {
  code: 'USDC',
  name: 'USD Coin',
  icon: '💵',
  operationTypes: ['both'] as OperationType[],
  depositEnabled: true,
  withdrawalEnabled: true,
  fees: {
    deposit: {
      type: 'flat' as const,
      flatAmount: 1.99,
      currency: 'USD',
    },
    withdrawal: {
      type: 'percent' as const,
      percent: 0.5,
      currency: 'USD',
    },
  },
  limits: {
    minDeposit: 10,
    maxDeposit: 10000,
    minWithdrawal: 10,
    maxWithdrawal: 5000,
    dailyLimit: 10000,
    monthlyLimit: 50000,
    currency: 'USD',
  },
  kyc: {
    level: 'basic' as KYCLevel,
    fields: [
      { name: 'first_name', label: 'First Name', required: true },
      { name: 'email', label: 'Email Address', required: true },
      { name: 'phone', label: 'Phone Number', required: false },
    ],
    estimatedTime: '< 2 minutes',
  },
  networks: ['ACH', 'Wire'],
  countries: ['US', 'CA'],
};

const mockProps: AnchorCapabilityCardProps = {
  anchorName: 'Test Anchor',
  domain: 'test.stellar.org',
  logoInitials: 'TA',
  accentColor: '#3b82f6',
  description: 'Test anchor for unit testing',
  assets: [mockAsset],
};

describe('AnchorCapabilityCard', () => {
  describe('Rendering with all service types', () => {
    it('renders anchor name and domain', () => {
      render(<AnchorCapabilityCard {...mockProps} />);
      expect(screen.getByText('Test Anchor')).toBeInTheDocument();
      expect(screen.getByText('test.stellar.org')).toBeInTheDocument();
    });

    it('renders description when provided', () => {
      render(<AnchorCapabilityCard {...mockProps} />);
      expect(screen.getByText('Test anchor for unit testing')).toBeInTheDocument();
    });

    it('renders logo initials', () => {
      render(<AnchorCapabilityCard {...mockProps} />);
      expect(screen.getByText('TA')).toBeInTheDocument();
    });

    it('displays asset count', () => {
      render(<AnchorCapabilityCard {...mockProps} />);
      expect(screen.getByText('1 asset')).toBeInTheDocument();
    });

    it('renders all supported assets', () => {
      const multiAssetProps = {
        ...mockProps,
        assets: [
          mockAsset,
          {
            ...mockAsset,
            code: 'XLM',
            name: 'Stellar Lumens',
            icon: '⭐',
          },
        ],
      };
      render(<AnchorCapabilityCard {...multiAssetProps} />);
      expect(screen.getByText('USDC')).toBeInTheDocument();
      expect(screen.getByText('XLM')).toBeInTheDocument();
      expect(screen.getByText('2 assets')).toBeInTheDocument();
    });

    it('shows operation badges for deposit and withdrawal', () => {
      render(<AnchorCapabilityCard {...mockProps} />);
      expect(screen.getByText('Deposit')).toBeInTheDocument();
      expect(screen.getByText('Withdraw')).toBeInTheDocument();
    });

    it('displays network badges', () => {
      render(<AnchorCapabilityCard {...mockProps} />);
      expect(screen.getAllByText('ACH').length).toBeGreaterThan(0);
      expect(screen.getAllByText('Wire').length).toBeGreaterThan(0);
    });
  });
});
