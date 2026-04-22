# 项目文档

## 项目定位

`pretext-rs` 是对原项目 [`pretext`](https://github.com/chenglou/pretext) 的 Rust 迁移版。

目标不是重新发明一套新的排版系统，而是：

- 迁移原项目核心文本分析、分段、断行、rich-inline 能力
- 在 Rust 环境下提供稳定可测的库接口
- 为服务端、桌面端、原生渲染器、AI 工作流提供可复用的文本布局基础设施
- 用自动化对比方式持续校验与上游 JS 行为的一致性

## 来源与归属

- 上游项目：`pretext`
- 上游仓库：`https://github.com/chenglou/pretext`
- 上游许可证：MIT
- 当前仓库：基于上游接口、行为、测试样本与项目结构，由 AI 辅助生成与迭代的 Rust 迁移版本

更详细的来源说明见 [NOTICE.md](../NOTICE.md)。

## 当前范围

### 已覆盖

- 核心库模块
  - `analysis`
  - `bidi`
  - `layout`
  - `line_break`
  - `line_text`
  - `measurement`
  - `rich_inline`
- 一部分 shared/tooling 纯逻辑模块
  - `test_data`
  - `navigation_state`
  - `diagnostic_utils`
- 若干 Rust CLI 工具
  - `accuracy_check`
  - `benchmark_check`
  - `compare_batch`
  - `corpus_status`
  - `keep_all_check`
  - `package_smoke_test`
  - `pre_wrap_check`
  - `status_dashboard`

### 未完全覆盖

- 浏览器页面
  - `pretext/pages/**`
- 浏览器 demo
  - `pretext/pages/demos/**`
- 强依赖浏览器自动化的工具
  - `browser-automation.ts`
  - `report-server.ts`
  - `probe-check.ts`
  - `corpus-check.ts`
  - `corpus-sweep.ts`
  - `corpus-taxonomy.ts`
  - `corpus-font-matrix.ts`
  - `build-demo-site.ts`

详见 [PORT_AUDIT.md](../PORT_AUDIT.md)。

## 目录结构

### 库

- `src/lib.rs`
  对外导出入口
- `src/analysis.rs`
  Unicode 分段、空白折叠、URL/数字/CJK/Arabic glue 规则
- `src/measurement.rs`
  测量抽象与默认启发式测量器
- `src/line_break.rs`
  断行 walker 与几何推进
- `src/layout.rs`
  公开 API 与 prepared 数据结构
- `src/rich_inline.rs`
  rich-inline 流式布局
- `src/bidi.rs`
  bidi segment level 元数据
- `src/line_text.rs`
  光标范围 materialize 为文本

### 工具

- `src/bin/*.rs`
  迁移后的 Rust CLI
- `examples/*.rs`
  用法示例
- `tools/compare_pretext.mjs`
  Node 侧上游 JS 对比脚本

### 管理文档

- `MIGRATION_PLAN.md`
  迁移计划
- `PORT_AUDIT.md`
  迁移覆盖审计
- `NOTICE.md`
  来源、版权与归属说明

## 测试与验证

### Rust 测试

```sh
cargo test
```

### Example 编译验证

```sh
cargo test --examples
```

### 上游 JS 对比

```sh
npm_config_cache=/tmp/npm-cache npm install --prefix pretext --no-save tsx typescript
CARGO_HOME=/tmp/cargo-home ./pretext/node_modules/.bin/tsx tools/compare_pretext.mjs
```

当前 compare 脚本已经覆盖：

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

## 设计取舍

### 为什么不直接照搬浏览器 canvas

原始 `pretext` 的测量基于浏览器 canvas/DOM。Rust 版目前采用：

- 可替换的 `TextMeasurer` trait
- 默认 `HeuristicTextMeasurer`

这样做的原因：

- Rust 环境不默认具备浏览器 canvas
- 更适合服务端、命令行、桌面应用复用
- 易于测试与批量对比

如果后续需要更强字体保真度，可以在不改核心 API 的前提下接入真实 font engine。

### 为什么保留 compare 脚本

仅靠 Rust 单侧测试不足以证明“和上游一致”。  
因此仓库保留了 JS 对比链路，直接执行上游 `pretext/src/layout.ts` 与 Rust 输出逐项比较。

## 后续建议

优先级建议：

1. 继续扩大 compare case 覆盖范围
2. 清理 `line_break.rs` 的内部实现与编译 warning
3. 再决定是否迁移浏览器 demo/tooling 层
