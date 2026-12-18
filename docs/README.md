# Documentation

This directory contains project documentation.

## Contents

- [`performance.md`](./performance.md) — Benchmark timings for the contract hot paths.

## Regenerating the performance table

`docs/performance.md` is generated — do not edit it by hand. Regenerate it from the
criterion benches in `benches/hot_paths.rs`:

```sh
make perf-docs
```

The script writes the resulting table to `docs/performance.md`. Re-run it whenever
the benchmarked hot paths change, and commit the regenerated
file alongside the change.
