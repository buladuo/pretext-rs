# 接口文档

本文档描述 `pretext-rs` 当前公开 API。

## 总览

顶层导出来自 [src/lib.rs](../src/lib.rs)。

主要分为四类：

- 核心布局 API
- rich-inline API
- 测量与辅助 API
- 诊断/共享辅助模块

## 核心布局 API

### `prepare`

```rust
fn prepare(text: &str, font: &str, options: Option<PrepareOptions>) -> PreparedText
```

作用：

- 对文本做一次性分析与测量
- 返回可重复布局的 prepared 结果

适用场景：

- 只关心高度和行数
- 不需要访问结构化 segments

### `prepare_with_segments`

```rust
fn prepare_with_segments(
    text: &str,
    font: &str,
    options: Option<PrepareOptions>,
) -> PreparedTextWithSegments
```

作用：

- 和 `prepare` 一样做预处理
- 额外暴露 `segments`、`kinds`、`seg_levels`、`breakable_fit_advances`

适用场景：

- 需要手工逐行渲染
- 需要 line cursor / range
- 需要诊断信息

### `layout`

```rust
fn layout(prepared: &PreparedText, max_width: f64, line_height: f64) -> LayoutResult
```

返回：

- `line_count`
- `height`

特点：

- 热路径 API
- 不返回具体文本行

### `layout_with_lines`

```rust
fn layout_with_lines(
    prepared: &PreparedTextWithSegments,
    max_width: f64,
    line_height: f64,
) -> LayoutLinesResult
```

返回：

- `line_count`
- `height`
- `lines`

每个 `LayoutLine` 包含：

- `text`
- `width`
- `start`
- `end`

### `layout_next_line`

```rust
fn layout_next_line(
    prepared: &PreparedTextWithSegments,
    start: &LayoutCursor,
    max_width: f64,
) -> Option<LayoutLine>
```

适用场景：

- 逐行流式布局
- 不同宽度逐行变化
- 围绕浮动元素/复杂版式布局

### `layout_next_line_range`

```rust
fn layout_next_line_range(
    prepared: &PreparedTextWithSegments,
    start: &LayoutCursor,
    max_width: f64,
) -> Option<LayoutLineRange>
```

和 `layout_next_line` 的区别：

- 返回 range，不直接 materialize 文本

### `materialize_line_range`

```rust
fn materialize_line_range(
    prepared: &PreparedTextWithSegments,
    line: &LayoutLineRange,
) -> LayoutLine
```

作用：

- 把之前的 `LayoutLineRange` 再变回可显示文本

### `walk_line_ranges`

```rust
fn walk_line_ranges<F>(
    prepared: &PreparedTextWithSegments,
    max_width: f64,
    on_line: F,
) -> usize
where
    F: FnMut(LayoutLineRange)
```

作用：

- 逐行遍历 range
- 不直接分配每行文本

### `measure_line_stats`

```rust
fn measure_line_stats(prepared: &PreparedTextWithSegments, max_width: f64) -> LineStats
```

返回：

- `line_count`
- `max_line_width`

### `measure_natural_width`

```rust
fn measure_natural_width(prepared: &PreparedTextWithSegments) -> f64
```

作用：

- 计算“不是容器宽度强制换行”时的自然宽度

## 选项类型

### `PrepareOptions`

```rust
pub struct PrepareOptions {
    pub white_space: Option<WhiteSpaceMode>,
    pub word_break: Option<WordBreakMode>,
}
```

### `WhiteSpaceMode`

- `Normal`
- `PreWrap`

### `WordBreakMode`

- `Normal`
- `KeepAll`

### `SegmentBreakKind`

- `Text`
- `Space`
- `PreservedSpace`
- `Tab`
- `Glue`
- `ZeroWidthBreak`
- `SoftHyphen`
- `HardBreak`

## 光标与行结构

### `LayoutCursor`

```rust
pub struct LayoutCursor {
    pub segment_index: usize,
    pub grapheme_index: usize,
}
```

含义：

- `segment_index`
  当前 segment 下标
- `grapheme_index`
  当前 segment 内 grapheme 下标

### `LayoutLine`

```rust
pub struct LayoutLine {
    pub text: String,
    pub width: f64,
    pub start: LayoutCursor,
    pub end: LayoutCursor,
}
```

### `LayoutLineRange`

```rust
pub struct LayoutLineRange {
    pub width: f64,
    pub start: LayoutCursor,
    pub end: LayoutCursor,
}
```

## rich-inline API

### `prepare_rich_inline`

```rust
fn prepare_rich_inline(items: &[RichInlineItem]) -> PreparedRichInline
```

### `layout_next_rich_inline_line_range`

```rust
fn layout_next_rich_inline_line_range(
    prepared: &PreparedRichInline,
    max_width: f64,
    start: Option<RichInlineCursor>,
) -> Option<RichInlineLineRange>
```

### `materialize_rich_inline_line_range`

```rust
fn materialize_rich_inline_line_range(
    prepared: &PreparedRichInline,
    line: &RichInlineLineRange,
) -> RichInlineLine
```

### `walk_rich_inline_line_ranges`

```rust
fn walk_rich_inline_line_ranges<F>(
    prepared: &PreparedRichInline,
    max_width: f64,
    on_line: F,
) -> usize
where
    F: FnMut(RichInlineLineRange)
```

### `measure_rich_inline_stats`

```rust
fn measure_rich_inline_stats(
    prepared: &PreparedRichInline,
    max_width: f64,
) -> RichInlineStats
```

### `RichInlineItem`

```rust
pub struct RichInlineItem {
    pub text: String,
    pub font: String,
    pub break_behavior: RichInlineBreak,
    pub extra_width: f64,
}
```

### `RichInlineBreak`

- `Normal`
- `Never`

## 测量 API

### `TextMeasurer`

```rust
pub trait TextMeasurer: Send + Sync {
    fn measure_text(&self, text: &str, font: &str) -> f64;
}
```

### `set_text_measurer`

```rust
fn set_text_measurer(measurer: Arc<dyn TextMeasurer>)
```

作用：

- 替换默认测量器

### `HeuristicTextMeasurer`

默认测量器。  
特点：

- 可测试
- 无浏览器依赖
- 适合 CLI / 服务端 / 自动化对比

## 共享辅助模块

### `navigation_state`

用途：

- 构造和解析 hash-based 导航状态

导出：

- `NavigationPhase`
- `NavigationPhaseState`
- `build_navigation_phase_hash`
- `build_navigation_report_hash`
- `read_navigation_phase_state`
- `read_navigation_report_text`

### `diagnostic_utils`

用途：

- 诊断 unit 拆分
- line content 修整
- break context 格式化

### `test_data`

用途：

- 提供一批跨语言文本样本、字号和宽度集合

## 简单示例

### 基础布局

```rust
use pretext_rs::{layout, prepare};

let prepared = prepare("Hello 世界", "16px Test Sans", None);
let result = layout(&prepared, 120.0, 20.0);
assert!(result.line_count >= 1);
```

### 逐行流式布局

```rust
use pretext_rs::{LayoutCursor, layout_next_line, prepare_with_segments};

let prepared = prepare_with_segments("foo bar baz", "16px Test Sans", None);
let mut cursor = LayoutCursor::default();

while let Some(line) = layout_next_line(&prepared, &cursor, 60.0) {
    println!("{:?}", line.text);
    cursor = line.end;
}
```

### rich-inline

```rust
use pretext_rs::{
    RichInlineBreak, RichInlineItem, layout_next_rich_inline_line_range,
    materialize_rich_inline_line_range, prepare_rich_inline,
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
        font: "700 12px Test Sans".into(),
        break_behavior: RichInlineBreak::Never,
        extra_width: 18.0,
    },
]);

if let Some(range) = layout_next_rich_inline_line_range(&prepared, 160.0, None) {
    let line = materialize_rich_inline_line_range(&prepared, &range);
    println!("{:?}", line.fragments);
}
```
