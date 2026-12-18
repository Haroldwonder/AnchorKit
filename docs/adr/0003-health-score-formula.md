# 0003. Anchor health score formula (weighted, tiered, computed on demand)

- **Status:** Accepted
- **Date:** 2026-12-18 (recorded; the decision predates this ADR)
- **Related issues:** #1671

## Context

Callers need one comparable number for anchor quality instead of combining
uptime, reputation and settlement time themselves.

## Decision

`get_anchor_health_score` returns a 0-100 score computed from cached metadata:
`(40 × uptime + 35 × reputation + 25 × speed) / 100`.

- **Weights:** uptime affects every transaction, so it weighs most; reputation
  reflects long-term reliability; speed is irrelevant if the anchor is down.
- **Tiered speed:** ≤300s = 100, ≤600s = 80, ≤1800s = 60, ≤3600s = 40,
  otherwise 20.
- **Not stored:** the score is calculated on each call. Missing or expired
  metadata surfaces as `CacheNotFound` / `CacheExpired`.

See [Anchor Health Score](../features/ANCHOR_HEALTH_SCORE.md) for usage.

## Alternatives considered

- **Continuous speed function (e.g. inverse):** sensitive to outliers and harder
  to explain; small differences such as 5 vs 6 minutes are not meaningful.
- **Storing the score:** adds invalidation and storage cost for cheap arithmetic.

## Consequences

- Scores are as fresh as the metadata cache, and unavailable without it.
- Scores jump at tier boundaries.
- Changing weights or tiers changes results for every caller and needs a new ADR.
