import React from 'react';
import { render } from '@testing-library/react';
import { SunIcon, MoonIcon } from '../PlaygroundIcons';

describe('PlaygroundIcons', () => {
  describe('SunIcon', () => {
    it('should render the sun icon', () => {
      const { container } = render(<SunIcon />);
      const svg = container.querySelector('svg');
      expect(svg).toBeInTheDocument();
      expect(container.querySelector('circle')).toBeInTheDocument();
    });

    it('should have proper sizing applied', () => {
      const { container } = render(<SunIcon />);
      const svg = container.querySelector('svg');
      expect(svg).toHaveClass('w-3.5');
      expect(svg).toHaveClass('h-3.5');
    });

    it('should have viewBox for scalability', () => {
      const { container } = render(<SunIcon />);
      const svg = container.querySelector('svg');
      expect(svg).toHaveAttribute('viewBox', '0 0 24 24');
    });
  });

  describe('MoonIcon', () => {
    it('should render the moon icon', () => {
      const { container } = render(<MoonIcon />);
      const svg = container.querySelector('svg');
      expect(svg).toBeInTheDocument();
      expect(container.querySelector('path')).toBeInTheDocument();
    });

    it('should have proper sizing applied', () => {
      const { container } = render(<MoonIcon />);
      const svg = container.querySelector('svg');
      expect(svg).toHaveClass('w-3.5');
      expect(svg).toHaveClass('h-3.5');
    });

    it('should use currentColor for styling', () => {
      const { container } = render(<MoonIcon />);
      const svg = container.querySelector('svg');
      expect(svg).toHaveAttribute('stroke', 'currentColor');
    });
  });
});
