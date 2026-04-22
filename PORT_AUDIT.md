# Port Audit

## Already Ported

- Core library modules from `pretext/src/`
  - `analysis.ts` -> `src/analysis.rs`
  - `bidi.ts` -> `src/bidi.rs`
  - `layout.ts` -> `src/layout.rs`
  - `line-break.ts` -> `src/line_break.rs`
  - `line-text.ts` -> `src/line_text.rs`
  - `measurement.ts` -> `src/measurement.rs`
  - `rich-inline.ts` -> `src/rich_inline.rs`
- Shared test data
  - `pretext/src/test-data.ts` -> `src/test_data.rs`
- Shared navigation hash logic
  - `pretext/shared/navigation-state.ts` -> `src/navigation_state.rs`
- Diagnostic helpers with pure Rust equivalents
  - `pretext/pages/diagnostic-utils.ts` -> `src/diagnostic_utils.rs`
- Tooling equivalents added as Rust binaries
  - `pre_wrap_check`
  - `keep_all_check`
  - `accuracy_check`
  - `benchmark_check`
  - `package_smoke_test`
  - `corpus_check` (offline report parser)
  - `corpus_sweep` (offline report summarizer)
  - `corpus_taxonomy` (offline classifier)
  - `corpus_font_matrix` (offline summary printer)
  - `corpus_status`
  - `status_dashboard`
  - `generate_bidi_data`
  - `build_demo_site`

## Still Not Fully Ported

These areas are still browser- or site-specific and do not yet have a Rust equivalent:

- `pretext/pages/*.html`
- `pretext/pages/*.ts`
- `pretext/pages/demos/**/*.html`
- `pretext/pages/demos/**/*.ts`
- `pretext/scripts/browser-automation.ts`
- `pretext/scripts/corpus-check.ts` browser-driven collection is not ported; offline report parsing/printing is ported
- `pretext/scripts/corpus-font-matrix.ts` browser-driven collection is not ported; offline summary handling is ported
- `pretext/scripts/corpus-sweep.ts` browser-driven collection is not ported; offline report summarization is ported
- `pretext/scripts/corpus-taxonomy.ts` browser-driven collection is not ported; offline classification is ported
- `pretext/scripts/generate-bidi-data.ts` is ported, but Rust core no longer depends on generated TS bidi tables
- `pretext/scripts/probe-check.ts`
- `pretext/scripts/report-server.ts`
- `pretext/scripts/status-dashboard.ts` is ported, but browser-produced benchmark/corpus snapshots are still external inputs
- Browser accuracy/probe pages that depend on DOM measurement and automation

## Current Status

- Core Rust crate functionality is implemented and tested.
- Rust examples and Rust CLI checks compile and run.
- The remaining gap is mostly the browser/demo/site toolchain rather than the core layout engine.
