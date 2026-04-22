# pretext-rs

`pretext-rs` 是原项目 [`pretext`](https://github.com/chenglou/pretext) 的 Rust 迁移版。

## 说明

- 上游项目：`pretext`
- 上游 npm 包：`@chenglou/pretext`
- 上游许可证：MIT
- 当前仓库：基于上游接口、行为、测试样本和项目结构，由 AI 辅助生成与迭代的 Rust 版本

版权来源与归属说明见 [NOTICE.md](./NOTICE.md)。

## 文档

- 项目文档：[docs/PROJECT.md](./docs/PROJECT.md)
- 接口文档：[docs/API.md](./docs/API.md)
- 迁移计划：[MIGRATION_PLAN.md](./MIGRATION_PLAN.md)
- 迁移审计：[PORT_AUDIT.md](./PORT_AUDIT.md)

## 项目定位

本项目的目标是把 `pretext` 的核心文本分析、断行、rich-inline 能力迁移到 Rust，并在 Rust 环境中提供：

- 可复用的库接口
- 可运行的 CLI 工具
- 可扩展的测量抽象
- 可对照上游 JS 的一致性验证链路

## 当前测量模型

`pretext-rs` 使用可替换的 `TextMeasurer` trait。

- 默认实现：`HeuristicTextMeasurer`
- 设计目的：让库能在无浏览器、无 GUI 的 Rust 环境里稳定运行和测试
- 如需替换：可通过 `set_text_measurer(...)` 注入自己的测量器

## 能力对照

| 能力 | 原 `pretext` | `pretext-rs` | 说明 |
| --- | --- | --- | --- |
| `prepare` / `layout` | 有 | 有 | 核心 API 已迁移 |
| `prepareWithSegments` / 手工逐行布局 | 有 | 有 | 已迁移 |
| `layoutNextLine` / `walkLineRanges` / `measureLineStats` | 有 | 有 | 已迁移 |
| `rich-inline` | 有 | 有 | 已迁移 |
| bidi segment levels | 有 | 有 | 已迁移 |
| JS 与 Rust 行为对比链路 | 无 Rust 版 | 有 | 本仓库新增 |
| 浏览器 canvas/DOM 测量 | 有 | 无原生浏览器依赖 | Rust 版改为可替换测量抽象 |
| 浏览器 demo 页面 | 有 | 未完整迁移 | 见 `PORT_AUDIT.md` |
| 浏览器自动化校验脚本 | 有 | 未完整迁移 | 见 `PORT_AUDIT.md` |
| Rust CLI 工具 | 无 | 有 | 本仓库新增 |

## 简单示例

### 基础布局

```rust
use pretext_rs::{PrepareOptions, WhiteSpaceMode, layout, prepare};

let prepared = prepare(
    "AGI 春天到了. بدأت الرحلة 🚀",
    "16px Test Sans",
    Some(PrepareOptions {
        white_space: Some(WhiteSpaceMode::Normal),
        word_break: None,
    }),
);

let result = layout(&prepared, 320.0, 20.0);
assert!(result.line_count >= 1);
```

### rich-inline

```rust
use pretext_rs::{
    RichInlineBreak, RichInlineItem, layout_next_rich_inline_line_range,
    prepare_rich_inline,
};

let prepared = prepare_rich_inline(&[
    RichInlineItem {
        text: "Ship ".into(),
        font: "16px Test Sans".into(),
        break_behavior: RichInlineBreak::Normal,
        extra_width: 0.0,
    },
    RichInlineItem {
        text: "@maya".into(),
        font: "16px Test Sans".into(),
        break_behavior: RichInlineBreak::Never,
        extra_width: 12.0,
    },
]);

let line = layout_next_rich_inline_line_range(&prepared, 320.0, None);
assert!(line.is_some());
```

## 验证

### Rust 测试

```sh
cargo test
```

### Examples

```sh
cargo run --example basic_layout
cargo run --example manual_lines
cargo run --example rich_inline
cargo run --example custom_measurer
cargo run --example pre_wrap
cargo run --example variable_width
```

### Rust CLI

```sh
cargo run --bin pre_wrap_check
cargo run --bin keep_all_check
cargo run --bin accuracy_check
cargo run --bin benchmark_check
cargo run --bin package_smoke_test
cargo run --bin corpus_check -- --input=corpus-report.json
cargo run --bin corpus_sweep -- --input=corpus-sweep-report.json
cargo run --bin corpus_taxonomy -- --input=corpus-taxonomy-report.json
cargo run --bin corpus_font_matrix -- --input=corpus-font-matrix.json
cargo run --bin corpus_status
cargo run --bin status_dashboard
cargo run --bin generate_bidi_data
cargo run --bin build_demo_site
```

### 上游 JS 对比

```sh
npm_config_cache=/tmp/npm-cache npm install --prefix pretext --no-save tsx typescript
CARGO_HOME=/tmp/cargo-home ./pretext/node_modules/.bin/tsx tools/compare_pretext.mjs
```

当前 compare 脚本已经覆盖多类 `layout.test.ts` 场景，并能直接比较：

- `prepareWithSegments`
- `layout`
- `layoutWithLines`
- `layoutNextLine`
- `walkLineRanges`
- `measureLineStats`
- `soft-hyphen`
- `ZWSP`
- `pre-wrap`
- `keep-all`
- Arabic no-space punctuation
- CJK opening punctuation carry
- mixed-script
- variable-width streaming

当前 JS/Rust compare 覆盖：29 组 case，其中包含 rich-inline 对比。
