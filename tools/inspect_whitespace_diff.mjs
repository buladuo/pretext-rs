import { spawnSync } from 'node:child_process'
import path from 'node:path'
import process from 'node:process'

const FONT = '16px Test Sans'
const LINE_HEIGHT = 19
const ROOT = process.cwd()

const emojiPresentationRe = /\p{Emoji_Presentation}/u
const punctuationRe = /[.,!?;:%)\]}'"”’»›…—-]/u
const decimalDigitRe = /\p{Nd}/u

function parseArg(name, fallback = null) {
  const prefix = `--${name}=`
  const value = process.argv.find(arg => arg.startsWith(prefix))
  return value ? value.slice(prefix.length) : fallback
}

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

const layoutMod = await import(path.join(ROOT, 'pretext/src/layout.ts'))

function normalizeLine(line) {
  return {
    text: line.text,
    width: Number(line.width.toFixed(6)),
    start: line.start,
    end: line.end,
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

function printCase(label, jsResult, rustResult) {
  console.log(`\n=== ${label} ===`)
  console.log(`text: ${JSON.stringify(jsResult.text)}`)
  console.log(`font: ${jsResult.font}`)
  console.log(`whiteSpace: ${jsResult.whiteSpace ?? 'normal'}`)
  console.log(`wordBreak: ${jsResult.wordBreak ?? 'normal'}`)
  console.log('\nsegments:')

  const maxSegments = Math.max(jsResult.segments.length, rustResult.segments.length)
  for (let i = 0; i < maxSegments; i++) {
    console.log(`  [${i}]`)
    console.log(
      `    JS   segment=${JSON.stringify(jsResult.segments[i] ?? null)} kind=${jsResult.kinds[i] ?? null} width=${jsResult.segmentWidths[i] ?? null}`,
    )
    console.log(
      `    Rust segment=${JSON.stringify(rustResult.segments[i] ?? null)} kind=${rustResult.kinds[i] ?? null} width=${rustResult.segmentWidths[i] ?? null}`,
    )
  }

  for (let index = 0; index < jsResult.widths.length; index++) {
    const jsWidth = jsResult.widths[index]
    const rustWidth = rustResult.widths[index]
    console.log(`\nwidth=${jsWidth.width}`)
    console.log(
      `  summary: JS lineCount=${jsWidth.lineCount} height=${jsWidth.height} | Rust lineCount=${rustWidth.lineCount} height=${rustWidth.height}`,
    )
    console.log(
      `  stats:   JS ${JSON.stringify(jsWidth.stats)} | Rust ${JSON.stringify(rustWidth.stats)}`,
    )

    const maxLines = Math.max(jsWidth.lines.length, rustWidth.lines.length)
    for (let lineIndex = 0; lineIndex < maxLines; lineIndex++) {
      const jsLine = jsWidth.lines[lineIndex]
      const rustLine = rustWidth.lines[lineIndex]
      console.log(`  line ${lineIndex}:`)
      console.log(
        `    JS   ${jsLine ? `${JSON.stringify(jsLine.text)} width=${jsLine.width} start=${jsLine.start.segmentIndex}:${jsLine.start.graphemeIndex} end=${jsLine.end.segmentIndex}:${jsLine.end.graphemeIndex}` : 'null'}`,
      )
      console.log(
        `    Rust ${rustLine ? `${JSON.stringify(rustLine.text)} width=${rustLine.width} start=${rustLine.start.segmentIndex}:${rustLine.start.graphemeIndex} end=${rustLine.end.segmentIndex}:${rustLine.end.graphemeIndex}` : 'null'}`,
      )
    }

    console.log(`  streamed:`)
    const maxStreamed = Math.max(jsWidth.streamedLines.length, rustWidth.streamedLines.length)
    for (let lineIndex = 0; lineIndex < maxStreamed; lineIndex++) {
      console.log(`    ${lineIndex}: JS=${JSON.stringify(jsWidth.streamedLines[lineIndex] ?? null)} | Rust=${JSON.stringify(rustWidth.streamedLines[lineIndex] ?? null)}`)
    }

    console.log(`  ranges:`)
    const maxRanges = Math.max(jsWidth.ranges.length, rustWidth.ranges.length)
    for (let rangeIndex = 0; rangeIndex < maxRanges; rangeIndex++) {
      console.log(`    ${rangeIndex}: JS=${JSON.stringify(jsWidth.ranges[rangeIndex] ?? null)} | Rust=${JSON.stringify(rustWidth.ranges[rangeIndex] ?? null)}`)
    }
  }
}

const text = parseArg('text')
const widthsArg = parseArg('widths')
const whiteSpace = parseArg('whiteSpace')
const wordBreak = parseArg('wordBreak')
const font = parseArg('font', FONT)

let cases
if (text !== null) {
  if (widthsArg === null) {
    throw new Error('When --text is provided, --widths is required.')
  }
  cases = [
    {
      label: 'custom',
      text,
      font,
      whiteSpace,
      wordBreak,
      widths: widthsArg.split(',').map(value => Number.parseFloat(value)),
    },
  ]
} else {
  cases = [
    {
      label: 'normal trailing space hangs',
      text: 'Hello ',
      font: FONT,
      widths: [measureWidth('Hello', FONT), 200],
    },
    {
      label: 'pre-wrap hanging spaces visible',
      text: 'foo   bar',
      font: FONT,
      whiteSpace: 'pre-wrap',
      widths: [measureWidth('foo', FONT) + 0.1, 200],
    },
    {
      label: 'pre-wrap leading spaces after break',
      text: 'foo\n  bar baz',
      font: FONT,
      whiteSpace: 'pre-wrap',
      widths: [62, 200],
    },
    {
      label: 'pre-wrap whitespace-only middle line',
      text: 'foo\n  \nbar',
      font: FONT,
      whiteSpace: 'pre-wrap',
      widths: [200],
    },
    {
      label: 'pre-wrap trailing spaces before break',
      text: 'foo  \nbar',
      font: FONT,
      whiteSpace: 'pre-wrap',
      widths: [200],
    },
    {
      label: 'pre-wrap trailing tab before break',
      text: 'foo\t\nbar',
      font: FONT,
      whiteSpace: 'pre-wrap',
      widths: [200],
    },
    {
      label: 'pre-wrap tab stop reset',
      text: 'foo\n\tbar',
      font: FONT,
      whiteSpace: 'pre-wrap',
      widths: [200],
    },
    {
      label: 'pre-wrap trailing final break',
      text: 'a\n',
      font: FONT,
      whiteSpace: 'pre-wrap',
      widths: [200],
    },
    {
      label: 'pre-wrap double hard break',
      text: '\n\n',
      font: FONT,
      whiteSpace: 'pre-wrap',
      widths: [200],
    },
  ]
}

const rustBatch = spawnSync(
  'cargo',
  ['run', '--quiet', '--bin', 'compare_batch'],
  {
    cwd: ROOT,
    input: JSON.stringify({ cases, richCases: [] }),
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

const rustByLabel = new Map(JSON.parse(rustBatch.stdout).results.map(result => [result.label, result]))

for (const testCase of cases) {
  const prepared = layoutMod.prepareWithSegments(testCase.text, testCase.font, {
    whiteSpace: testCase.whiteSpace,
    wordBreak: testCase.wordBreak,
  })

  const jsResult = {
    label: testCase.label,
    text: testCase.text,
    font: testCase.font,
    whiteSpace: testCase.whiteSpace,
    wordBreak: testCase.wordBreak,
    segments: prepared.segments,
    kinds: prepared.kinds,
    segmentWidths: prepared.widths.map(width => Number(width.toFixed(6))),
    widths: testCase.widths.map(width => {
      const result = layoutMod.layoutWithLines(prepared, width, LINE_HEIGHT)
      const streamedLines = collectStreamedLines(prepared, width)
      const ranges = []
      layoutMod.walkLineRanges(prepared, width, line => ranges.push({
        width: Number(line.width.toFixed(6)),
        start: line.start,
        end: line.end,
      }))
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
  }

  const rustResult = rustByLabel.get(testCase.label)
  printCase(testCase.label, jsResult, rustResult)
}
