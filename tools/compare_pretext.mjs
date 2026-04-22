import { spawnSync } from 'node:child_process'
import path from 'node:path'
import process from 'node:process'

const FONT = '16px Test Sans'
const LINE_HEIGHT = 19
const ROOT = process.cwd()

const emojiPresentationRe = /\p{Emoji_Presentation}/u
const punctuationRe = /[.,!?;:%)\]}'"”’»›…—-]/u
const decimalDigitRe = /\p{Nd}/u

function isWideCharacter(ch) {
  const code = ch.codePointAt(0)
  return (
    (code >= 0x4e00 && code <= 0x9fff) ||
    (code >= 0x3400 && code <= 0x4dbf) ||
    (code >= 0xf900 && code <= 0xfaff) ||
    (code >= 0x2f800 && code <= 0x2fa1f) ||
    (code >= 0x20000 && code <= 0x2a6df) ||
    (code >= 0x2a700 && code <= 0x2b73f) ||
    (code >= 0x2b740 && code <= 0x2b81f) ||
    (code >= 0x2b820 && code <= 0x2ceaf) ||
    (code >= 0x2ceb0 && code <= 0x2ebef) ||
    (code >= 0x2ebf0 && code <= 0x2ee5d) ||
    (code >= 0x30000 && code <= 0x3134f) ||
    (code >= 0x31350 && code <= 0x323af) ||
    (code >= 0x323b0 && code <= 0x33479) ||
    (code >= 0x3000 && code <= 0x303f) ||
    (code >= 0x3040 && code <= 0x309f) ||
    (code >= 0x30a0 && code <= 0x30ff) ||
    (code >= 0x3130 && code <= 0x318f) ||
    (code >= 0xac00 && code <= 0xd7af) ||
    (code >= 0xff00 && code <= 0xffef)
  )
}

function parseFontSize(font) {
  const match = font.match(/(\d+(?:\.\d+)?)\s*px/)
  return match ? Number.parseFloat(match[1]) : 16
}

function measureWidth(text, font) {
  const fontSize = parseFontSize(font)
  let width = 0
  let previousWasDecimalDigit = false

  for (const ch of text) {
    if (ch === ' ') {
      width += fontSize * 0.33
      previousWasDecimalDigit = false
    } else if (ch === '\t') {
      width += fontSize * 1.32
      previousWasDecimalDigit = false
    } else if (emojiPresentationRe.test(ch) || ch === '\uFE0F') {
      width += fontSize
      previousWasDecimalDigit = false
    } else if (decimalDigitRe.test(ch)) {
      width += fontSize * (previousWasDecimalDigit ? 0.48 : 0.52)
      previousWasDecimalDigit = true
    } else if (isWideCharacter(ch)) {
      width += fontSize
      previousWasDecimalDigit = false
    } else if (punctuationRe.test(ch)) {
      width += fontSize * 0.4
      previousWasDecimalDigit = false
    } else {
      width += fontSize * 0.6
      previousWasDecimalDigit = false
    }
  }

  return width
}

class TestCanvasRenderingContext2D {
  font = ''

  measureText(text) {
    return { width: measureWidth(text, this.font) }
  }
}

class TestOffscreenCanvas {
  constructor(_width, _height) {}

  getContext(_kind) {
    return new TestCanvasRenderingContext2D()
  }
}

globalThis.OffscreenCanvas = TestOffscreenCanvas

const cases = [
  {
    label: 'latin basic',
    text: 'Alpha beta gamma',
    font: FONT,
    widths: [40, 60, 80, 200],
  },
  {
    label: 'zwsp',
    text: 'alpha\u200Bbeta',
    font: FONT,
    widths: [10, 40, 80],
  },
  {
    label: 'soft hyphen',
    text: 'foo trans\u00ADatlantic',
    font: FONT,
    widths: [82, 120, 200],
  },
  {
    label: 'arabic punctuation',
    text: 'مرحبا، عالم؟',
    font: FONT,
    widths: [60, 100, 200],
  },
  {
    label: 'url',
    text: 'see https://example.com/reports/q3?lang=ar&mode=full now',
    font: FONT,
    widths: [80, 120, 200],
  },
  {
    label: 'cjk punctuation',
    text: '中文，测试。',
    font: FONT,
    widths: [32, 48, 80],
  },
  {
    label: 'hangul compatibility jamo',
    text: 'ㅋㅋㅋ 진짜',
    font: FONT,
    widths: [measureWidth('ㅋㅋ', FONT) + 0.1, 64, 120],
  },
  {
    label: 'cjk annotation brackets',
    text: '서울(Seoul)과',
    font: FONT,
    widths: [56, 96, 160],
  },
  {
    label: 'mixed script',
    text: 'Hello 世界 مرحبا 🌍 test',
    font: FONT,
    widths: [80, 120, 200],
  },
  {
    label: 'pre-wrap',
    text: 'foo\n  bar baz\n\tquux',
    font: FONT,
    whiteSpace: 'pre-wrap',
    widths: [62, 80, 200],
  },
  {
    label: 'keep-all',
    text: 'A 中文测试',
    font: FONT,
    wordBreak: 'keep-all',
    widths: [32.1, 60, 120],
  },
  {
    label: 'quotes by context',
    text: 'said "hello" there',
    font: FONT,
    widths: [60, 100, 160],
  },
  {
    label: 'numeric time range',
    text: 'window 7:00-9:00 only',
    font: FONT,
    widths: [80, 120, 180],
  },
  {
    label: 'ascii punctuation chain',
    text: 'foo;bar foo:bar foo,bar as;lkdfjals;k',
    font: FONT,
    widths: [64, 96, 160],
  },
  {
    label: 'cjk opening carry',
    text: '作者はさつき、「下人',
    font: FONT,
    widths: [32, 64, 120],
  },
  {
    label: 'pre-wrap whitespace middle line',
    text: 'foo\n  \nbar',
    font: FONT,
    whiteSpace: 'pre-wrap',
    widths: [80, 200],
  },
  {
    label: 'pre-wrap consecutive tabs',
    text: 'a\t\tb',
    font: FONT,
    whiteSpace: 'pre-wrap',
    widths: [40, 80, 120],
  },
  {
    label: 'pre-wrap tab before hard break',
    text: 'foo\t\nbar',
    font: FONT,
    whiteSpace: 'pre-wrap',
    widths: [80, 200],
  },
  {
    label: 'pre-wrap trailing final break',
    text: 'a\n',
    font: FONT,
    whiteSpace: 'pre-wrap',
    widths: [80, 200],
  },
  {
    label: 'pre-wrap double hard break',
    text: '\n\n',
    font: FONT,
    whiteSpace: 'pre-wrap',
    widths: [80, 200],
  },
  {
    label: 'keep-all mixed no-space',
    text: '日本語foo-bar',
    font: FONT,
    wordBreak: 'keep-all',
    widths: [58.1, 120],
  },
  {
    label: 'long word break',
    text: 'Superlongword',
    font: FONT,
    widths: [28.9, 48, 80],
  },
  {
    label: 'cjk numeric run',
    text: '中文11111111111111111',
    font: FONT,
    widths: [42.1, 80, 120],
  },
  {
    label: 'soft hyphen overflow later space',
    text: 'foo trans\u00ADatlantic labels',
    font: FONT,
    widths: [144.1, 180, 240],
  },
  {
    label: 'chunked zero width line-start normalization',
    text: 'x\u00AD A\u200B B',
    font: FONT,
    widths: [measureWidth('x A', FONT) + 0.1, 80, 120],
  },
  {
    label: 'pre-wrap soft hyphen preserved-space ordering',
    text: 'A\nbا \u00ADb، b',
    font: FONT,
    whiteSpace: 'pre-wrap',
    compareSegLevels: false,
    widths: [measureWidth('bا b، ', FONT) + 0.1, 120, 200],
  },
  {
    label: 'overlong breakable after content',
    text: 'foo abcdefghijk',
    font: FONT,
    widths: [48.1, 72, 120],
  },
  {
    label: 'repeated punctuation',
    text: '=== heading ===',
    font: FONT,
    widths: [40, 80, 120],
  },
  {
    label: 'arabic no-space punctuation',
    text: 'فيقول:وعليك السلام',
    font: FONT,
    widths: [64, 96, 160],
  },
  {
    label: 'variable-width corpus-ish',
    text: 'foo trans\u00ADatlantic said "hello" to 世界 and waved. According to محمد الأحمد, alpha\u200Bbeta 🚀',
    font: FONT,
    widths: [64, 72, 84, 92, 108, 116, 128, 140, 160, 180],
    variableWidths: [140, 72, 108, 64, 160, 84, 116, 70, 180, 92, 128, 76],
    compareStats: false,
  },
  {
    label: 'variable-width pre-wrap',
    text: 'foo\n  bar baz\n\tquux quuz',
    font: FONT,
    whiteSpace: 'pre-wrap',
    widths: [62, 80, 200],
    variableWidths: [200, 62, 80, 200, 72, 200],
  },
]

const richCases = [
  {
    label: 'rich-inline mention',
    items: [
      { text: 'Ship ', font: FONT },
      { text: '@maya', font: '700 12px Test Sans', breakBehavior: 'never', extraWidth: 18 },
      { text: "'s rich note wraps cleanly", font: FONT },
    ],
    widths: [120, 180, 320],
  },
  {
    label: 'rich-inline collapsed boundary',
    items: [
      { text: '  Hello', font: FONT },
      { text: '   ', font: FONT },
      { text: 'world  ', font: FONT },
    ],
    widths: [60, 120],
  },
]

function normalizeLine(line) {
  return {
    text: line.text,
    width: Number(line.width.toFixed(6)),
    start: line.start,
    end: line.end,
  }
}

function normalizeWidthResult(result) {
  return {
    width: Number(result.width.toFixed(6)),
    lineCount: result.lineCount,
    height: Number(result.height.toFixed(6)),
    lines: result.lines.map(normalizeLine),
  }
}

function normalizeRange(range) {
  return {
    width: Number(range.width.toFixed(6)),
    start: range.start,
    end: range.end,
  }
}

function normalizeRichCursor(cursor) {
  return {
    itemIndex: cursor.itemIndex,
    segmentIndex: cursor.segmentIndex,
    graphemeIndex: cursor.graphemeIndex,
  }
}

function normalizeRichRange(range) {
  return {
    width: Number(range.width.toFixed(6)),
    end: normalizeRichCursor(range.end),
    fragments: range.fragments.map(fragment => ({
      itemIndex: fragment.itemIndex,
      gapBefore: Number(fragment.gapBefore.toFixed(6)),
      occupiedWidth: Number(fragment.occupiedWidth.toFixed(6)),
      start: fragment.start,
      end: fragment.end,
    })),
  }
}

function normalizeRichLine(line) {
  return {
    width: Number(line.width.toFixed(6)),
    end: normalizeRichCursor(line.end),
    fragments: line.fragments.map(fragment => ({
      itemIndex: fragment.itemIndex,
      text: fragment.text,
      gapBefore: Number(fragment.gapBefore.toFixed(6)),
      occupiedWidth: Number(fragment.occupiedWidth.toFixed(6)),
      start: fragment.start,
      end: fragment.end,
    })),
  }
}

function collectStreamedLines(prepared, width, start = { segmentIndex: 0, graphemeIndex: 0 }) {
  const lines = []
  let cursor = { ...start }

  while (true) {
    const line = layoutMod.layoutNextLine(prepared, cursor, width)
    if (line === null) break
    lines.push(normalizeLine(line))
    cursor = line.end
  }

  return lines
}

function collectStreamedLinesWithWidths(prepared, widths, start = { segmentIndex: 0, graphemeIndex: 0 }) {
  const lines = []
  let cursor = { ...start }

  for (const width of widths) {
    const line = layoutMod.layoutNextLine(prepared, cursor, width)
    if (line === null) break
    lines.push(normalizeLine(line))
    cursor = line.end
  }

  return lines
}

function sameValue(a, b) {
  return JSON.stringify(a) === JSON.stringify(b)
}

function summarizeMismatch(label, jsResult, rustResult) {
  const testCase = cases.find(testCase => testCase.label === label)
  const compareStats = testCase?.compareStats ?? true
  const compareSegLevels = testCase?.compareSegLevels ?? true

  if (!sameValue(jsResult.segments, rustResult.segments)) {
    return {
      label,
      field: 'segments',
      js: jsResult.segments,
      rust: rustResult.segments,
    }
  }

  if (!sameValue(jsResult.kinds, rustResult.kinds)) {
    return {
      label,
      field: 'kinds',
      js: jsResult.kinds,
      rust: rustResult.kinds,
    }
  }

  if (!sameValue(jsResult.breakableCounts, rustResult.breakableCounts)) {
    return {
      label,
      field: 'breakableCounts',
      js: jsResult.breakableCounts,
      rust: rustResult.breakableCounts,
    }
  }

  if (!sameValue(jsResult.discretionaryHyphenWidth, rustResult.discretionaryHyphenWidth)) {
    return {
      label,
      field: 'discretionaryHyphenWidth',
      js: jsResult.discretionaryHyphenWidth,
      rust: rustResult.discretionaryHyphenWidth,
    }
  }

  if (compareSegLevels && !sameValue(jsResult.segLevels, rustResult.segLevels)) {
    return {
      label,
      field: 'segLevels',
      js: jsResult.segLevels,
      rust: rustResult.segLevels,
    }
  }

  for (let i = 0; i < jsResult.widths.length; i++) {
    const jsWidth = jsResult.widths[i]
    const rustWidth = rustResult.widths[i]
    if (!sameValue(jsWidth.lines, rustWidth.lines)) {
      return {
        label,
        field: `width:${jsWidth.width}:lines`,
        js: jsWidth.lines,
        rust: rustWidth.lines,
      }
    }
    if (!sameValue(jsWidth.streamedLines, rustWidth.streamedLines)) {
      return {
        label,
        field: `width:${jsWidth.width}:streamedLines`,
        js: jsWidth.streamedLines,
        rust: rustWidth.streamedLines,
      }
    }
    if (!sameValue(jsWidth.ranges, rustWidth.ranges)) {
      return {
        label,
        field: `width:${jsWidth.width}:ranges`,
        js: jsWidth.ranges,
        rust: rustWidth.ranges,
      }
    }
    if (!sameValue(jsWidth.lineCount, rustWidth.lineCount) || !sameValue(jsWidth.height, rustWidth.height)) {
      return {
        label,
        field: `width:${jsWidth.width}:summary`,
        js: { lineCount: jsWidth.lineCount, height: jsWidth.height },
        rust: { lineCount: rustWidth.lineCount, height: rustWidth.height },
      }
    }
    if (compareStats && !sameValue(jsWidth.stats, rustWidth.stats)) {
      return {
        label,
        field: `width:${jsWidth.width}:stats`,
        js: jsWidth.stats,
        rust: rustWidth.stats,
      }
    }
  }

  if (!sameValue(jsResult.variableStream, rustResult.variableStream)) {
    return {
      label,
      field: 'variableStream',
      js: jsResult.variableStream,
      rust: rustResult.variableStream,
    }
  }

  return null
}

const layoutMod = await import(path.join(ROOT, 'pretext/src/layout.ts'))
const richInlineMod = await import(path.join(ROOT, 'pretext/src/rich-inline.ts'))
const rustBatch = spawnSync(
  'cargo',
  ['run', '--quiet', '--bin', 'compare_batch'],
  {
    cwd: ROOT,
    input: JSON.stringify({ cases, richCases }),
    encoding: 'utf8',
    env: {
      ...process.env,
      CARGO_HOME: process.env.CARGO_HOME || '/tmp/cargo-home',
    },
  },
)

if (rustBatch.status !== 0) {
  process.stderr.write(rustBatch.stdout)
  process.stderr.write(rustBatch.stderr)
  process.exit(rustBatch.status ?? 1)
}

const rustResults = JSON.parse(rustBatch.stdout).results
const rustByLabel = new Map(rustResults.map(result => [result.label, result]))
const rustRichResults = JSON.parse(rustBatch.stdout).richResults
const rustRichByLabel = new Map(rustRichResults.map(result => [result.label, result]))

const mismatches = []

for (const testCase of cases) {
  const prepared = layoutMod.prepareWithSegments(testCase.text, testCase.font, {
    whiteSpace: testCase.whiteSpace,
    wordBreak: testCase.wordBreak,
  })

  const jsResult = {
    label: testCase.label,
    segments: prepared.segments,
    kinds: prepared.kinds,
    breakableCounts: prepared.breakableFitAdvances.map(advances => (advances === null ? null : advances.length)),
    discretionaryHyphenWidth: Number(prepared.discretionaryHyphenWidth.toFixed(6)),
    segLevels: prepared.segLevels === null ? null : Array.from(prepared.segLevels),
    widths: testCase.widths.map(width => {
      const result = layoutMod.layoutWithLines(prepared, width, LINE_HEIGHT)
      const streamedLines = collectStreamedLines(prepared, width)
      const ranges = []
      layoutMod.walkLineRanges(prepared, width, line => {
        ranges.push(normalizeRange(line))
      })
      const stats = layoutMod.measureLineStats(prepared, width)
      return {
        width: Number(width.toFixed(6)),
        lineCount: result.lineCount,
        height: Number(result.height.toFixed(6)),
        lines: result.lines.map(normalizeLine),
        streamedLines,
        ranges,
        stats: {
          lineCount: stats.lineCount,
          maxLineWidth: Number(stats.maxLineWidth.toFixed(6)),
        },
      }
    }),
    variableStream: testCase.variableWidths
      ? collectStreamedLinesWithWidths(prepared, testCase.variableWidths)
      : null,
  }

  const rustResult = rustByLabel.get(testCase.label)
  if (!rustResult) {
    mismatches.push({ label: testCase.label, reason: 'missing rust result' })
    continue
  }

  const normalizedRust = {
    label: rustResult.label,
    segments: rustResult.segments,
    kinds: rustResult.kinds,
    breakableCounts: rustResult.breakableCounts,
    discretionaryHyphenWidth: Number(rustResult.discretionaryHyphenWidth.toFixed(6)),
    segLevels: rustResult.segLevels,
    widths: rustResult.widths.map(widthResult => ({
      width: Number(widthResult.width.toFixed(6)),
      lineCount: widthResult.lineCount,
      height: Number(widthResult.height.toFixed(6)),
      lines: widthResult.lines.map(normalizeLine),
      streamedLines: widthResult.streamedLines.map(normalizeLine),
      ranges: widthResult.ranges.map(normalizeRange),
      stats: {
        lineCount: widthResult.stats.lineCount,
        maxLineWidth: Number(widthResult.stats.maxLineWidth.toFixed(6)),
      },
    })),
    variableStream: rustResult.variableStream === null ? null : rustResult.variableStream.map(normalizeLine),
  }

  const mismatch = summarizeMismatch(testCase.label, jsResult, normalizedRust)
  if (mismatch !== null) {
    mismatches.push(mismatch)
  }
}

for (const testCase of richCases) {
  const prepared = richInlineMod.prepareRichInline(
    testCase.items.map(item => ({
      text: item.text,
      font: item.font,
      break: item.breakBehavior === 'never' ? 'never' : 'normal',
      extraWidth: item.extraWidth,
    })),
  )

  const jsResult = {
    label: testCase.label,
    widths: testCase.widths.map(width => {
      const ranges = []
      richInlineMod.walkRichInlineLineRanges(prepared, width, line => {
        ranges.push(normalizeRichRange(line))
      })
      const lines = ranges.map(range =>
        normalizeRichLine(richInlineMod.materializeRichInlineLineRange(prepared, range)),
      )
      const stats = richInlineMod.measureRichInlineStats(prepared, width)
      return {
        width: Number(width.toFixed(6)),
        ranges,
        lines,
        stats: {
          lineCount: stats.lineCount,
          maxLineWidth: Number(stats.maxLineWidth.toFixed(6)),
        },
      }
    }),
  }

  const rustResult = rustRichByLabel.get(testCase.label)
  if (!rustResult) {
    mismatches.push({ label: testCase.label, reason: 'missing rust rich result' })
    continue
  }

  const normalizedRust = {
    label: rustResult.label,
    widths: rustResult.widths.map(widthResult => ({
      width: Number(widthResult.width.toFixed(6)),
      ranges: widthResult.ranges.map(range => ({
        width: Number(range.width.toFixed(6)),
        end: range.end,
        fragments: range.fragments.map(fragment => ({
          itemIndex: fragment.itemIndex,
          gapBefore: Number(fragment.gapBefore.toFixed(6)),
          occupiedWidth: Number(fragment.occupiedWidth.toFixed(6)),
          start: fragment.start,
          end: fragment.end,
        })),
      })),
      lines: widthResult.lines.map(line => ({
        width: Number(line.width.toFixed(6)),
        end: line.end,
        fragments: line.fragments.map(fragment => ({
          itemIndex: fragment.itemIndex,
          text: fragment.text,
          gapBefore: Number(fragment.gapBefore.toFixed(6)),
          occupiedWidth: Number(fragment.occupiedWidth.toFixed(6)),
          start: fragment.start,
          end: fragment.end,
        })),
      })),
      stats: {
        lineCount: widthResult.stats.lineCount,
        maxLineWidth: Number(widthResult.stats.maxLineWidth.toFixed(6)),
      },
    })),
  }

  if (!sameValue(jsResult, normalizedRust)) {
    mismatches.push({
      label: testCase.label,
      field: 'rich-inline',
      js: jsResult,
      rust: normalizedRust,
    })
  }
}

if (mismatches.length === 0) {
  console.log(`All ${cases.length + richCases.length} compare cases matched.`)
  process.exit(0)
}

console.error(`Found ${mismatches.length} mismatched cases.`)
for (const mismatch of mismatches) {
  console.error(`\n[${mismatch.label}]`)
  if (mismatch.reason) {
    console.error(mismatch.reason)
    continue
  }
  console.error(`field: ${mismatch.field}`)
  console.error('JS:', JSON.stringify(mismatch.js, null, 2))
  console.error('Rust:', JSON.stringify(mismatch.rust, null, 2))
}
process.exit(1)
