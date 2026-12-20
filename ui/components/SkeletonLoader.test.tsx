import React from 'react';
import { render, screen } from '@testing-library/react';
import { SkeletonLoader } from './SkeletonLoader';

describe('SkeletonLoader', () => {
  describe('Default rendering', () => {
    it('renders with default props', () => {
      render(<SkeletonLoader />);

      const skeleton = screen.getByRole('status');
      expect(skeleton).toBeInTheDocument();
      expect(skeleton).toHaveAttribute('aria-busy', 'true');
      expect(skeleton).toHaveAttribute('aria-label', 'Loading content');
    });

    it('renders rect variant by default', () => {
      const { container } = render(<SkeletonLoader width={120} height={24} />);

      const skeleton = screen.getByRole('status');
      expect(skeleton).toBeInTheDocument();

      // rect variant renders a single skeleton block (no list rows / table grid)
      const block = container.querySelector('[role="status"] > div:not(style):not(span)') as HTMLElement;
      expect(block).toBeInTheDocument();
      expect(block.style.width).toBe('120px');
      expect(block.style.height).toBe('24px');
      expect(block.style.borderRadius).toBe('6px');
    });

    it('has proper accessibility attributes', () => {
      render(<SkeletonLoader ariaLabel="Loading transaction details" />);

      const skeleton = screen.getByRole('status');
      expect(skeleton).toHaveAttribute('aria-busy', 'true');
      expect(skeleton).toHaveAttribute('aria-label', 'Loading transaction details');
      expect(screen.getByText('Loading transaction details')).toBeInTheDocument();
    });
  });

  describe('Custom width and height props', () => {
    it('applies custom width as string', () => {
      const { container } = render(<SkeletonLoader width="200px" height={20} />);

      const block = container.querySelector('[role="status"] > div:not(style):not(span)') as HTMLElement;
      expect(block).toHaveStyle({ width: '200px' });
    });

    it('applies custom width as number', () => {
      const { container } = render(<SkeletonLoader width={150} height={20} />);

      const block = container.querySelector('[role="status"] > div:not(style):not(span)') as HTMLElement;
      expect(block).toHaveStyle({ width: '150px' });
    });

    it('applies custom height as string', () => {
      const { container } = render(<SkeletonLoader width={100} height="50px" />);

      const block = container.querySelector('[role="status"] > div:not(style):not(span)') as HTMLElement;
      expect(block).toHaveStyle({ height: '50px' });
    });
  });
});
