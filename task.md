# pretext-rs Upstream Sync Task

## 目标

定期把 `./pretext` 里的上游 `pretext` 最新改动同步到当前 Rust 仓库。

要求：

- 必须先用 `git` 获取上游最新提交和 diff
- 必须根据 diff 更新 Rust 实现，而不是只更新 vendored `pretext/`
- 必须补齐必要的 Rust 测试和 JS/Rust compare case
- 必须跑验证，确认 Rust 行为继续对齐 upstream

## 当前基线

- 当前上游目录：`./pretext`
- 当前同步到的 upstream 提交：`f201433`
- 当前同步日期：`2026-04-21`

## 每次同步都执行

### 1. 检查当前状态

```sh
git status --short --branch
git -C pretext status --short --branch
git -C pretext rev-parse HEAD
git -C pretext remote -v
```

### 2. 获取 upstream 最新提交

```sh
git -C pretext fetch origin
git -C pretext log --oneline --no-decorate HEAD..origin/main
git -C pretext diff --stat HEAD..origin/main -- src shared README.md CHANGELOG.md DEVELOPMENT.md AGENTS.md pages scripts
git -C pretext diff --name-only HEAD..origin/main -- src shared README.md CHANGELOG.md DEVELOPMENT.md AGENTS.md pages scripts
```

### 3. 优先分析这些文件

优先级从高到低：

1. `pretext/src/*.ts`
2. `pretext/shared/*.ts`
3. `pretext/src/layout.test.ts`
4. `tools/compare_pretext.mjs` 需要覆盖的新场景
5. `README.md` / `CHANGELOG.md` 中对行为边界的说明

说明：

- 如果上游只改文档，不改核心行为，可以只更新基线，不一定要改 Rust
- 如果上游改了 `layout.test.ts`，通常要把对应回归测试补到 Rust
- 如果上游改了 `src/analysis.ts`、`src/line-break.ts`、`src/layout.ts`、`src/bidi.ts`、`src/rich-inline.ts`，必须检查 Rust 端是否需要同步

### 4. 快进 upstream clone

确认 `pretext/` 没有本地脏改动后执行：

```sh
git -C pretext merge --ff-only origin/main
```

### 5. 按模块同步 Rust 代码

常见映射关系：

- `pretext/src/analysis.ts` -> `src/analysis.rs`
- `pretext/src/line-break.ts` -> `src/line_break.rs`
- `pretext/src/layout.ts` -> `src/layout.rs`
- `pretext/src/measurement.ts` -> `src/measurement.rs`
- `pretext/src/bidi.ts` -> `src/bidi.rs`
- `pretext/src/rich-inline.ts` -> `src/rich_inline.rs`
- `pretext/shared/navigation-state.ts` -> `src/navigation_state.rs`
- `pretext/pages/diagnostic-utils.ts` -> `src/diagnostic_utils.rs`

同步时必须做的事：

- 只按 upstream diff 改 Rust，不做无关重构
- 新增或修改行为时，补 Rust 单测
- 新增 compare 场景时，补 `tools/compare_pretext.mjs`
- 如果 compare helper 里的宽字符判断、heuristic 宽度规则被上游测试依赖，也要一起同步

### 6. 格式化和验证

先安装 compare 依赖：

```sh
npm_config_cache=/tmp/npm-cache npm install --prefix pretext --no-save tsx typescript
```

然后执行：

```sh
cargo fmt --all
CARGO_HOME=/tmp/cargo-home cargo test
CARGO_HOME=/tmp/cargo-home ./pretext/node_modules/.bin/tsx tools/compare_pretext.mjs
```

必要时补充执行：

```sh
CARGO_HOME=/tmp/cargo-home cargo test --lib
```

## 完成标准

只有同时满足下面条件，才算一次同步完成：

- `pretext/` 已经更新到新的 upstream 提交
- Rust 代码已经同步核心行为变更
- 新的 upstream 回归场景已经体现在 Rust 测试或 compare case 中
- `cargo test` 通过
- `tools/compare_pretext.mjs` 全部 case 匹配

## 输出格式

每次同步完成后，输出一份简短总结，至少包含：

- 本次同步前的 upstream 提交
- 本次同步后的 upstream 提交
- 上游涉及的核心提交列表
- 改动到的 Rust 文件
- 新增或更新的测试
- 验证结果
- 仍未迁移或暂时跳过的差异

## 执行约束

- 不要回退用户已有的本地修改
- 不要用主观猜测替代 upstream diff
- 不要只更新 `pretext/` 而不更新 Rust
- 不要跳过测试和 compare
- 如果全量 `cargo test` 因环境缓存目录不可写失败，使用 `CARGO_HOME=/tmp/cargo-home`

## 可直接复用的任务提示词

下面这段可以直接给 agent 重复执行：

```md
请同步这个仓库里的 upstream `pretext` 到最新版本。

要求：

1. 先检查 `./pretext` 当前 HEAD，并用 `git fetch` 获取 upstream 最新提交
2. 用 `git log` 和 `git diff` 分析 `HEAD..origin/main` 的核心改动，重点看 `pretext/src/*.ts`、`pretext/shared/*.ts`、`pretext/src/layout.test.ts`
3. 将上游核心行为改动同步到 Rust 代码，不要只更新 vendored `pretext/`
4. 必要时补 Rust 单测，并更新 `tools/compare_pretext.mjs`
5. 执行：
   - `cargo fmt --all`
   - `CARGO_HOME=/tmp/cargo-home cargo test`
   - `CARGO_HOME=/tmp/cargo-home ./pretext/node_modules/.bin/tsx tools/compare_pretext.mjs`
6. 最后给我一份简短总结：上游从哪个提交更新到哪个提交、Rust 改了哪些文件、验证结果如何

注意：

- 不要回退无关本地改动
- 不要跳过 diff 分析
- 如果上游只有文档改动，要明确说明没有需要同步的 Rust 行为变更
```
