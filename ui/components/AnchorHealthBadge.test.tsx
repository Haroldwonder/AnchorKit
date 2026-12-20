import React from 'react';
import { render, screen } from '@testing-library/react';
import '@testing-library/jest-dom';
import { AnchorHealthBadge } from './AnchorHealthBadge';

describe('AnchorHealthBadge', () => {
  describe('Tier boundaries', () => {
    it('labels score 0 as Poor', () => {
      render(<AnchorHealthBadge score={0} />);
      expect(screen.getByText('Poor')).toBeInTheDocument();
    });

    it('labels score 59 as Poor', () => {
      render(<AnchorHealthBadge score={59} />);
      expect(screen.getByText('Poor')).toBeInTheDocument();
    });

    it('labels score 60 as Fair', () => {
      render(<AnchorHealthBadge score={60} />);
      expect(screen.getByText('Fair')).toBeInTheDocument();
    });

    it('labels score 79 as Fair', () => {
      render(<AnchorHealthBadge score={79} />);
      expect(screen.getByText('Fair')).toBeInTheDocument();
    });

    it('labels score 80 as Healthy', () => {
      render(<AnchorHealthBadge score={80} />);
      expect(screen.getByText('Healthy')).toBeInTheDocument();
    });

    it('labels score 100 as Healthy', () => {
      render(<AnchorHealthBadge score={100} />);
      expect(screen.getByText('Healthy')).toBeInTheDocument();
    });
  });

  describe('Score clamping', () => {
    it('clamps negative scores to 0', () => {
      render(<AnchorHealthBadge score={-5} />);
      expect(screen.getByText('Poor')).toBeInTheDocument();
      expect(screen.getByText('· 0')).toBeInTheDocument();
    });

    it('clamps scores above 100 to 100', () => {
      render(<AnchorHealthBadge score={150} />);
      expect(screen.getByText('Healthy')).toBeInTheDocument();
      expect(screen.getByText('· 100')).toBeInTheDocument();
    });

    it('rounds fractional scores', () => {
      render(<AnchorHealthBadge score={79.6} />);
      expect(screen.getByText('· 80')).toBeInTheDocument();
      expect(screen.getByText('Healthy')).toBeInTheDocument();
    });
  });
});
