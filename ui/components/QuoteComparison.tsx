import React, { useState } from 'react';

export interface Quote {
  id: string;
  rate: number;
  fee: number;
  minAmount?: number;
  maxAmount?: number;
  validUntil: number;
  health?: string;
}

export interface QuoteComparisonProps {
  quotes: Quote[];
}

type SortKey = 'rate' | 'fee' | 'minAmount' | 'maxAmount' | 'validUntil' | 'health';

export const QuoteComparison: React.FC<QuoteComparisonProps> = ({ quotes }) => {
  const [sortKey, setSortKey] = useState<SortKey>('rate');
  const [asc, setAsc] = useState(true);
  const sorted = [...quotes].sort((a, b) => {
    const av = a[sortKey] ?? 0;
    const bv = b[sortKey] ?? 0;
    let comparison: number;
    if (typeof av === 'number' && typeof bv === 'number') {
      comparison = av === bv ? 0 : av > bv ? 1 : -1;
    } else {
      comparison = String(av).localeCompare(String(bv));
    }
    return asc ? comparison : -comparison;
  });
  const bestRate = quotes.length > 0
    ? Math.min(...quotes.map((quote) => quote.rate))
    : null;
  const toggle = (k: SortKey) => {
    if (sortKey === k) setAsc(!asc); else { setSortKey(k); setAsc(true); }
  };
  return (
    <table>
      <thead>
        <tr>
          {(['rate','fee','minAmount','maxAmount','validUntil','health'] as SortKey[]).map((k) => (
            <th key={k} onClick={() => toggle(k)} style={{ cursor: 'pointer' }} tabIndex={0} onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') toggle(k); }}>{k}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {sorted.length === 0 ? (
          <tr>
            <td colSpan={6} role="status">No quotes available</td>
          </tr>
        ) : sorted.map((q) => (
          <tr key={q.id}>
            <td
              className={q.rate === bestRate ? 'best-rate' : undefined}
              data-testid={q.rate === bestRate ? 'best-rate' : undefined}
              aria-label={q.rate === bestRate ? 'Best rate' : undefined}
            >
              {q.rate}
            </td>
            <td>{q.fee}</td>
            <td>{q.minAmount}</td>
            <td>{q.maxAmount}</td>
            <td>{new Date(q.validUntil).toLocaleTimeString()}</td>
            <td>{q.health}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
};
