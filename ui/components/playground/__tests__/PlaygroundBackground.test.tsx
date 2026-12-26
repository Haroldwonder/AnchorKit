import React from 'react';
import { render } from '@testing-library/react';
import { PlaygroundBackground } from '../PlaygroundBackground';

describe('PlaygroundBackground', () => {
  it('marks the decorative background container as aria-hidden', () => {
    const { container, rerender } = render(
      <PlaygroundBackground dark={false} neon="#00f5d4" />,
    );

    expect(container.firstChild).toHaveAttribute('aria-hidden', 'true');

    rerender(<PlaygroundBackground dark={true} neon="#00f5d4" />);
    expect(container.firstChild).toHaveAttribute('aria-hidden', 'true');
  });

  it('renders grid and ambient glows in light theme without dark-only scanline or corner brackets', () => {
    const { container } = render(
      <PlaygroundBackground dark={false} neon="#00f5d4" />,
    );

    expect(container.querySelector('.playground-scanline-sweep')).not.toBeInTheDocument();
    // Root wrapper contains <style>, grid div, and 2 ambient glow divs
    const divs = container.firstElementChild?.querySelectorAll(':scope > div');
    expect(divs).toHaveLength(3);
  });

  it('renders scanline and corner brackets in dark theme', () => {
    const { container } = render(
      <PlaygroundBackground dark={true} neon="#00f5d4" />,
    );

    expect(container.querySelector('.playground-scanline-sweep')).toBeInTheDocument();
    // Root wrapper contains <style>, grid div, 2 ambient glow divs, scanline container, and 4 corner brackets
    const divs = container.firstElementChild?.querySelectorAll(':scope > div');
    expect(divs).toHaveLength(8);
  });

  it('includes prefers-reduced-motion media query to disable scanline animation', () => {
    const { container } = render(
      <PlaygroundBackground dark={true} neon="#00f5d4" />,
    );

    const styleEl = container.querySelector('style');
    expect(styleEl).toBeInTheDocument();
    expect(styleEl?.textContent).toContain('@media (prefers-reduced-motion: reduce)');
    expect(styleEl?.textContent).toContain('animation: none');
  });
});
