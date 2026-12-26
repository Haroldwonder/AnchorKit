import React from 'react';
import { render, screen, fireEvent } from '@testing-library/react';
import { PlaygroundHeader } from '../PlaygroundHeader';

const defaultProps = {
  dark: false,
  onToggleTheme: jest.fn(),
  neon: '#00f5d4',
  neonDim: 'rgba(0, 245, 212, 0.1)',
  borderCol: 'rgba(0, 0, 0, 0.1)',
  textCol: '#111827',
  mutedCol: '#6b7280',
};

describe('PlaygroundHeader', () => {
  beforeEach(() => {
    jest.clearAllMocks();
  });

  it('renders the header title and subtitle', () => {
    render(<PlaygroundHeader {...defaultProps} />);

    expect(screen.getByRole('banner')).toBeInTheDocument();
    expect(screen.getByText('ANCHORKIT')).toBeInTheDocument();
    expect(screen.getByText('SEP API PLAYGROUND')).toBeInTheDocument();
  });

  it('renders light mode theme toggle attributes and moon icon when dark is false', () => {
    render(<PlaygroundHeader {...defaultProps} dark={false} />);

    const toggle = screen.getByRole('button', { name: 'Switch to dark mode' });
    expect(toggle).toHaveAttribute('aria-pressed', 'false');
    expect(toggle).toHaveAttribute('title', 'Switch to dark mode');

    const svg = toggle.querySelector('svg');
    expect(svg).toBeInTheDocument();
    expect(svg?.querySelector('path')).toBeInTheDocument();
    expect(svg?.querySelector('circle')).not.toBeInTheDocument();
  });

  it('renders dark mode theme toggle attributes and sun icon when dark is true', () => {
    render(<PlaygroundHeader {...defaultProps} dark={true} />);

    const toggle = screen.getByRole('button', { name: 'Switch to light mode' });
    expect(toggle).toHaveAttribute('aria-pressed', 'true');
    expect(toggle).toHaveAttribute('title', 'Switch to light mode');

    const svg = toggle.querySelector('svg');
    expect(svg).toBeInTheDocument();
    expect(svg?.querySelector('circle')).toBeInTheDocument();
  });

  it('calls onToggleTheme when the theme toggle button is clicked and updates on rerender', () => {
    const onToggleTheme = jest.fn();
    const { rerender } = render(
      <PlaygroundHeader {...defaultProps} dark={false} onToggleTheme={onToggleTheme} />,
    );

    const lightToggle = screen.getByRole('button', { name: 'Switch to dark mode' });
    fireEvent.click(lightToggle);
    expect(onToggleTheme).toHaveBeenCalledTimes(1);

    rerender(<PlaygroundHeader {...defaultProps} dark={true} onToggleTheme={onToggleTheme} />);

    const darkToggle = screen.getByRole('button', { name: 'Switch to light mode' });
    expect(darkToggle).toHaveAttribute('aria-pressed', 'true');
    fireEvent.click(darkToggle);
    expect(onToggleTheme).toHaveBeenCalledTimes(2);
  });

  it('hides theme toggle icons from assistive technology with aria-hidden', () => {
    const { rerender } = render(<PlaygroundHeader {...defaultProps} dark={false} />);
    const moonSvg = screen.getByRole('button', { name: 'Switch to dark mode' }).querySelector('svg');
    expect(moonSvg).toHaveAttribute('aria-hidden', 'true');

    rerender(<PlaygroundHeader {...defaultProps} dark={true} />);
    const sunSvg = screen.getByRole('button', { name: 'Switch to light mode' }).querySelector('svg');
    expect(sunSvg).toHaveAttribute('aria-hidden', 'true');
  });
});
