import React from 'react';
import { render, screen } from '@testing-library/react';
import { AttestationPanel, AttestationEntry } from '../AttestationPanel';

const makeEntry = (overrides: Partial<AttestationEntry> = {}): AttestationEntry => ({
  id: 'att-1',
  subject: 'GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF',
  payloadHash: 'a'.repeat(64),
  timestamp: 1710000000,
  valid: true,
  ...overrides,
});

describe('AttestationPanel', () => {
  it('renders without crashing', () => {
    render(<AttestationPanel attestations={[]} />);
    expect(screen.getByLabelText('Attestation panel')).toBeInTheDocument();
  });

  it('shows an empty-state message when there are no attestations', () => {
    render(<AttestationPanel attestations={[]} />);
    expect(screen.getByRole('status')).toHaveTextContent('No attestations recorded yet.');
  });

  it('renders the correct number of list items', () => {
    const entries = [
      makeEntry({ id: '1' }),
      makeEntry({ id: '2', subject: 'GBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB' }),
      makeEntry({ id: '3', valid: false }),
    ];
    render(<AttestationPanel attestations={entries} />);
    const items = screen.getAllByRole('listitem');
    expect(items).toHaveLength(3);
  });

  it('shows the attestation count badge', () => {
    const entries = [makeEntry({ id: '1' }), makeEntry({ id: '2' })];
    render(<AttestationPanel attestations={entries} />);
    expect(screen.getByText('2')).toBeInTheDocument();
  });

  it('marks valid attestations with the Valid badge', () => {
    render(<AttestationPanel attestations={[makeEntry({ valid: true })]} />);
    expect(screen.getByLabelText('Valid')).toHaveTextContent('Valid');
  });

  it('marks revoked attestations with the Revoked badge', () => {
    render(<AttestationPanel attestations={[makeEntry({ valid: false })]} />);
    expect(screen.getByLabelText('Revoked')).toHaveTextContent('Revoked');
  });

  describe('AttestationPanel – submit form', () => {
    it('does not render the submit form when onSubmit is not provided', () => {
      render(<AttestationPanel attestations={[]} />);
      expect(screen.queryByLabelText('Submit attestation')).not.toBeInTheDocument();
    });
  });
});
