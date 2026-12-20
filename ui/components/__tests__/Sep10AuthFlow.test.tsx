import React from 'react';
import { render, screen, act } from '@testing-library/react';
import { AuthStatusBadge } from '../Sep10AuthFlow';

const t = (key: string) => {
  const map: Record<string, string> = {
    'common.expired': 'Expired',
    'common.authenticated': 'Authenticated',
    'common.reauthenticateRequired': 'Re-authenticate required',
    'common.sessionActive': 'Session active',
  };
  return map[key] ?? key;
};

const wallet = {
  address: 'GABCDEFGHIJKLMNOPQRSTUVWXYZ234567ABCDEFGHIJKLMNOPQRSTUV',
  network: 'Testnet',
};

const b64 = (obj: object) => Buffer.from(JSON.stringify(obj)).toString('base64');
const makeJwt = (payload: Record<string, unknown>) =>
  `${b64({ alg: 'HS256', typ: 'JWT' })}.${b64(payload)}.signature`;

describe('Sep10AuthFlow', () => {
  beforeEach(() => {
    jest.useFakeTimers();
  });

  afterEach(() => {
    jest.useRealTimers();
  });

  describe('token validity window (#1242)', () => {
    it('treats a freshly issued 24h token as fully valid', () => {
      const now = 1_700_000_000_000;
      jest.setSystemTime(now);
      const iat = Math.floor(now / 1000);
      const exp = iat + 24 * 60 * 60;
      const jwt = makeJwt({ iss: 'testanchor.stellar.org', sub: wallet.address, iat, exp });

      render(<AuthStatusBadge wallet={wallet} jwt={jwt} t={t} />);

      expect(screen.getByText('100.0%')).toBeInTheDocument();
      expect(screen.getByText('Authenticated')).toBeInTheDocument();
    });

    it('does not assume a 24h lifetime for a 1h token', () => {
      const now = 1_700_000_000_000;
      jest.setSystemTime(now);
      const iat = Math.floor(now / 1000);
      const exp = iat + 60 * 60;
      const jwt = makeJwt({ iss: 'testanchor.stellar.org', sub: wallet.address, iat, exp });

      render(<AuthStatusBadge wallet={wallet} jwt={jwt} t={t} />);

      expect(screen.getByText('100.0%')).toBeInTheDocument();
    });

    it('does not assume a 24h lifetime for a 7d token', () => {
      const now = 1_700_000_000_000;
      jest.setSystemTime(now);
      const iat = Math.floor(now / 1000);
      const exp = iat + 7 * 24 * 60 * 60;
      const jwt = makeJwt({ iss: 'testanchor.stellar.org', sub: wallet.address, iat, exp });

      render(<AuthStatusBadge wallet={wallet} jwt={jwt} t={t} />);

      expect(screen.getByText('100.0%')).toBeInTheDocument();
    });

    it('reports the true remaining fraction of a half-elapsed 2h token', () => {
      const now = 1_700_000_000_000;
      jest.setSystemTime(now);
      const iat = Math.floor(now / 1000) - 60 * 60;
      const exp = iat + 2 * 60 * 60;
      const jwt = makeJwt({ iss: 'testanchor.stellar.org', sub: wallet.address, iat, exp });

      render(<AuthStatusBadge wallet={wallet} jwt={jwt} t={t} />);

      expect(screen.getByText('50.0%')).toBeInTheDocument();
    });

    it('reports the true fraction of a 90-minute token one third through', () => {
      const now = 1_700_000_000_000;
      jest.setSystemTime(now);
      const iat = Math.floor(now / 1000) - 30 * 60;
      const exp = iat + 90 * 60;
      const jwt = makeJwt({ iss: 'testanchor.stellar.org', sub: wallet.address, iat, exp });

      render(<AuthStatusBadge wallet={wallet} jwt={jwt} t={t} />);

      expect(screen.getByText('66.7%')).toBeInTheDocument();
    });

    it('shows an em dash instead of a fabricated percentage when iat is absent', () => {
      const now = 1_700_000_000_000;
      jest.setSystemTime(now);
      const exp = Math.floor(now / 1000) + 60 * 60;
      const jwt = makeJwt({ iss: 'testanchor.stellar.org', sub: wallet.address, exp });

      render(<AuthStatusBadge wallet={wallet} jwt={jwt} t={t} />);

      expect(screen.getByText('—')).toBeInTheDocument();
    });

    it('tolerates a malformed jwt without throwing', () => {
      expect(() => {
        render(<AuthStatusBadge wallet={wallet} jwt="not-a-jwt" t={t} />);
      }).not.toThrow();

      expect(screen.getByText('TOKEN VALIDITY')).toBeInTheDocument();
    });
  });

  describe('expiry ticker (#1243)', () => {
    it('updates the remaining time as the clock ticks', () => {
      const now = 1_700_000_000_000;
      jest.setSystemTime(now);
      const iat = Math.floor(now / 1000);
      const exp = iat + 2 * 60 * 60;
      const jwt = makeJwt({ iss: 'testanchor.stellar.org', sub: wallet.address, iat, exp });

      render(<AuthStatusBadge wallet={wallet} jwt={jwt} t={t} />);

      expect(screen.getByText('2h 0m 0s')).toBeInTheDocument();

      act(() => {
        jest.advanceTimersByTime(1000);
      });

      expect(screen.getByText('1h 59m 59s')).toBeInTheDocument();
    });
  });
});
