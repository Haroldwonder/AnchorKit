import React from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import { AnchorSelector, AnchorOption } from './AnchorSelector';

const anchors: AnchorOption[] = [
  { id: 'a1', name: 'Alpha Anchor', endpoint: 'https://alpha.example.com', healthScore: 95 },
  { id: 'a2', name: 'Beta Anchor', endpoint: 'https://beta.example.com', healthScore: 72 },
  { id: 'a3', name: 'Gamma Anchor', endpoint: 'https://gamma.example.com', healthScore: 40 },
];

describe('AnchorSelector', () => {
  describe('Empty state', () => {
    it('renders a message when the anchors list is empty', () => {
      render(<AnchorSelector anchors={[]} onChange={jest.fn()} />);

      expect(screen.getByRole('status')).toHaveTextContent('No anchors available.');
    });
  });

  describe('Eligibility / minHealthScore', () => {
    it('disables anchors below minHealthScore', () => {
      render(<AnchorSelector anchors={anchors} onChange={jest.fn()} minHealthScore={60} />);

      expect(screen.getByRole('option', { name: /alpha anchor/i })).toHaveAttribute('aria-disabled', 'false');
      expect(screen.getByRole('option', { name: /beta anchor/i })).toHaveAttribute('aria-disabled', 'false');
      expect(screen.getByRole('option', { name: /gamma anchor/i })).toHaveAttribute('aria-disabled', 'true');
    });

    it('does not select a disabled anchor on click', () => {
      const onChange = jest.fn();
      render(<AnchorSelector anchors={anchors} onChange={onChange} minHealthScore={60} />);

      onChange.mockClear();
      fireEvent.click(screen.getByRole('option', { name: /gamma anchor/i }));

      expect(onChange).not.toHaveBeenCalled();
      expect(screen.getByRole('option', { name: /gamma anchor/i })).toHaveAttribute('aria-selected', 'false');
      expect(screen.getByRole('option', { name: /alpha anchor/i })).toHaveAttribute('aria-selected', 'true');
    });
  });

  describe('Best badge', () => {
    it('badges the highest-scoring eligible anchor as Best', () => {
      render(<AnchorSelector anchors={anchors} onChange={jest.fn()} />);

      const alphaOption = screen.getByRole('option', { name: /alpha anchor/i });
      expect(alphaOption).toHaveTextContent('Best');
      expect(screen.getByRole('option', { name: /beta anchor/i })).not.toHaveTextContent('Best');
    });

    it('excludes ineligible anchors from Best consideration', () => {
      const onChange = jest.fn();
      const lowOnlyBest: AnchorOption[] = [
        { id: 'low', name: 'Low Anchor', healthScore: 90 },
        { id: 'mid', name: 'Mid Anchor', healthScore: 70 },
        { id: 'high', name: 'High Anchor', healthScore: 50 },
      ];

      render(<AnchorSelector anchors={lowOnlyBest} onChange={onChange} minHealthScore={60} />);

      expect(screen.getByRole('option', { name: /low anchor/i })).toHaveTextContent('Best');
      expect(screen.getByRole('option', { name: /mid anchor/i })).not.toHaveTextContent('Best');
      expect(screen.getByRole('option', { name: /high anchor/i })).not.toHaveTextContent('Best');
      expect(screen.getByRole('option', { name: /high anchor/i })).toHaveAttribute('aria-disabled', 'true');
    });
  });
});
