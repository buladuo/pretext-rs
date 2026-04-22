# pretext-rs Migration Plan

| Step | Scope | Status | Notes |
| --- | --- | --- | --- |
| 1 | Audit the upstream TypeScript library and tests | Done | Core library lives in `pretext/src`, demos/scripts are secondary tooling. |
| 2 | Create the Rust crate structure and exported API surface | Done | `lib.rs`, module boundaries, dependencies, and shared types are in place. |
| 3 | Port Unicode analysis, segmentation, bidi metadata, and line-text helpers | Done | Whitespace normalization, glue rules, keep-all logic, bidi segment levels, and line materialization are implemented. |
| 4 | Port measurement cache and line-breaking state machine | Done | Measurement is pluggable, with a deterministic default Rust measurer and a fully Rust line walker. |
| 5 | Port public layout APIs and rich-inline helpers | Done | `prepare`, `layout`, line walking/materialization, and rich-inline helpers are exported from the crate. |
| 6 | Add module-local `#[cfg(test)]` coverage and run `cargo test` | Done | Every Rust module includes focused tests, and the full crate passes `cargo test`. |

## Boundaries

- Primary migration target: `pretext/src/*.ts`.
- Secondary tooling (`pages/`, `scripts/`, corpus dashboards) is excluded from the first-pass Rust port unless needed to support the library API.
- The Rust port exposes a deterministic default measurer and keeps the measurement layer pluggable for future real font-engine integration.
