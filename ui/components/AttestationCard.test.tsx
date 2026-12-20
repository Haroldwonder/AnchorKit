import React from 'react';
import { render, screen } from '@testing-library/react';
import { AttestationCard } from './AttestationCard';
import { useAttestation } from '../hooks/useAttestation';

jest.mock('../hooks/useAttestation');
jest.mock('../hooks/useCopyToClipboard', () => ({
  useCopyToClipboard: () => ({ copy: jest.fn() }),
}));

const mockedUseAttestation = useAttestation as jest.MockedFunction<typeof useAttestation>;

describe('AttestationCard', () => {
  const client = { fetchAttestation: jest.fn() };
  const timestamp = 1700000000000;

  it('renders subject, issuer, and timestamp', () => {
    mockedUseAttestation.mockReturnValue({
      attestation: {
        id: 'att-1',
        issuer: 'Issuer Alpha',
        subject: 'GBTESTSUBJECT',
        timestamp,
        payloadHash: 'abc123',
        revoked: false,
      },
      isLoading: false,
      error: null,
      refetch: jest.fn(),
    });

    render(<AttestationCard id="att-1" client={client} />);

    expect(screen.getByText('Issuer: Issuer Alpha')).toBeInTheDocument();
    expect(screen.getByText('Subject: GBTESTSUBJECT')).toBeInTheDocument();
    expect(screen.getByText(`Timestamp: ${new Date(timestamp).toLocaleString()}`)).toBeInTheDocument();
  });

  it.each([
    ['Revoked', { revoked: true, expiresAt: undefined }, 'Revoked'],
    ['Expired', { revoked: false, expiresAt: 1 }, 'Expired'],
  ])('shows %s state', (_label, fields, expected) => {
    mockedUseAttestation.mockReturnValue({
      attestation: {
        id: 'att-1',
        issuer: 'Issuer',
        subject: 'Subject',
        timestamp,
        payloadHash: 'hash',
        revoked: fields.revoked,
        expiresAt: fields.expiresAt,
      },
      isLoading: false,
      error: null,
      refetch: jest.fn(),
    });

    render(<AttestationCard id="att-1" client={client} />);

    expect(screen.getByText(expected)).toBeInTheDocument();
  });

  it('handles a missing expiresAt optional field', () => {
    mockedUseAttestation.mockReturnValue({
      attestation: {
        id: 'att-1',
        issuer: 'Issuer',
        subject: 'Subject',
        timestamp,
        payloadHash: 'hash',
        revoked: false,
      },
      isLoading: false,
      error: null,
      refetch: jest.fn(),
    });

    render(<AttestationCard id="att-1" client={client} />);

    expect(screen.getByText('Valid')).toBeInTheDocument();
  });
});
