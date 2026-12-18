import type { Meta, StoryObj } from '@storybook/react';
import React, { useState } from 'react';
import {
  generateInstallCommand,
  useCopyToClipboard,
} from '../ui/hooks/useCopyToClipboard';

const CopyToClipboardDemo: React.FC = () => {
  const [packageManager, setPackageManager] = useState<'npm' | 'yarn' | 'pnpm'>('npm');
  const { copy, isCopied } = useCopyToClipboard();
  const installCommand = generateInstallCommand('anchorkit-sdk', packageManager);

  return (
    <div>
      <h3>Copy Install Command</h3>
      <label>
        Package Manager:{' '}
        <select
          value={packageManager}
          onChange={(event) => setPackageManager(event.target.value as 'npm' | 'yarn' | 'pnpm')}
        >
          <option value="npm">npm</option>
          <option value="yarn">yarn</option>
          <option value="pnpm">pnpm</option>
        </select>
      </label>
      <pre>{installCommand}</pre>
      <button onClick={() => copy(installCommand)}>
        {isCopied ? 'Copied!' : 'Copy'}
      </button>
    </div>
  );
};

const meta = {
  title: 'Hooks/useCopyToClipboard',
  component: CopyToClipboardDemo,
  tags: ['autodocs'],
  parameters: {
    layout: 'padded',
  },
} satisfies Meta<typeof CopyToClipboardDemo>;

export default meta;
type Story = StoryObj<typeof meta>;

export const CompleteDemo: Story = {};
