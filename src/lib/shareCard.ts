// 今日战绩分享卡：用 Canvas 画一张 1080×1350 的图，保存或分享都用得上。画上去的文字跟界面语言走。
import { t } from '../i18n'

export interface ShareCardInput {
  date: string
  weekday: string
  /** 已经格式化好的金额（不含货币符号） */
  amount: string
  currency: string
  stateText: string
  targetText: string
  worked: string
  planned: string
  overtimeText: string
  progress: number
  monthText: string
  /** 相当于几份什么，已经拼好，如 "14 杯咖啡" */
  equivalentText: string
  quote: string | null
}

const WIDTH = 1080
const HEIGHT = 1350
const FONT = '"Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", "Segoe UI", sans-serif'
const NUM = '"Bahnschrift", "Segoe UI", "Microsoft YaHei UI", sans-serif'
/** 左右留白 84：所有内容都排在 [barX, barX + barW] 之间 */
const barX = 84
const barW = WIDTH - barX * 2

function rounded(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number): void {
  ctx.beginPath()
  ctx.moveTo(x + r, y)
  ctx.arcTo(x + w, y, x + w, y + h, r)
  ctx.arcTo(x + w, y + h, x, y + h, r)
  ctx.arcTo(x, y + h, x, y, r)
  ctx.arcTo(x, y, x + w, y, r)
  ctx.closePath()
}

export async function drawShareCard(input: ShareCardInput): Promise<Blob | null> {
  const canvas = document.createElement('canvas')
  canvas.width = WIDTH
  canvas.height = HEIGHT
  const ctx = canvas.getContext('2d')
  if (!ctx) return null

  // 背景
  const bg = ctx.createLinearGradient(0, 0, WIDTH, HEIGHT)
  bg.addColorStop(0, '#1d1a22')
  bg.addColorStop(1, '#100e12')
  ctx.fillStyle = bg
  ctx.fillRect(0, 0, WIDTH, HEIGHT)

  const glow = ctx.createRadialGradient(WIDTH, 0, 0, WIDTH, 0, 820)
  glow.addColorStop(0, 'rgba(245, 185, 66, 0.22)')
  glow.addColorStop(1, 'rgba(245, 185, 66, 0)')
  ctx.fillStyle = glow
  ctx.fillRect(0, 0, WIDTH, HEIGHT)

  // 标题
  ctx.textBaseline = 'alphabetic'
  ctx.textAlign = 'left'
  ctx.fillStyle = '#f5b942'
  ctx.font = `700 44px ${FONT}`
  ctx.fillText(t('card.title'), 84, 124)
  ctx.fillStyle = '#9b94a6'
  ctx.font = `400 34px ${FONT}`
  ctx.fillText(`${input.date}  ${input.weekday}  ·  ${input.stateText}`, 84, 180)

  // 金额：和货币符号一起放不进左右边距时，两者按原比例一起缩小字号
  ctx.textAlign = 'right'
  const amountFont = (size: number) => `600 ${size}px ${NUM}`
  const currencyFont = (size: number) => `600 ${size}px ${FONT}`
  // 货币符号的大小固定是金额的 0.42 倍
  const fits = (size: number) =>
    measure(ctx, input.amount, amountFont(size)) +
      measure(ctx, input.currency, currencyFont(Math.round(size * 0.42))) +
      12 <=
    barW
  let amountSize = input.amount.length > 9 ? 168 : 200
  for (; amountSize > 56 && !fits(amountSize); amountSize -= 8);
  ctx.font = amountFont(amountSize)
  const amountWidth = ctx.measureText(input.amount).width
  ctx.fillStyle = '#f5c24b'
  ctx.fillText(input.amount, WIDTH - 84, 460)
  ctx.textAlign = 'left'
  ctx.font = currencyFont(Math.round(amountSize * 0.42))
  ctx.fillStyle = '#b7b0bf'
  ctx.fillText(input.currency, WIDTH - 84 - amountWidth - ctx.measureText(input.currency).width - 12, 460)

  // 应得金额从大数字的左边缘起排；写长了也不越过右边界
  ctx.font = `400 34px ${FONT}`
  const targetX = Math.max(
    barX,
    Math.min(WIDTH - 84 - (amountWidth > 600 ? amountWidth : 600), WIDTH - 84 - ctx.measureText(input.targetText).width),
  )
  ctx.fillStyle = '#9b94a6'
  ctx.fillText(input.targetText, targetX, 530)

  // 进度
  rounded(ctx, barX, 610, barW, 28, 14)
  ctx.fillStyle = 'rgba(255, 255, 255, 0.08)'
  ctx.fill()
  const ratio = Math.min(1, Math.max(0, input.progress))
  if (ratio > 0) {
    rounded(ctx, barX, 610, Math.max(28, barW * ratio), 28, 14)
    const fill = ctx.createLinearGradient(barX, 0, barX + barW, 0)
    fill.addColorStop(0, '#d9891c')
    fill.addColorStop(1, '#ffe08a')
    ctx.fillStyle = fill
    ctx.fill()
  }
  ctx.fillStyle = '#b7b0bf'
  ctx.font = `400 32px ${NUM}`
  ctx.fillText(`${input.worked} / ${input.planned}`, barX, 690)
  ctx.textAlign = 'right'
  ctx.fillText(`${Math.round(ratio * 100)}%`, barX + barW, 690)
  ctx.textAlign = 'left'

  // 数据格
  const tiles: [string, string][] = [
    [t('card.month'), input.monthText],
    [t('card.overtime'), input.overtimeText],
    [t('card.equivalent'), input.equivalentText],
  ]
  const tileW = (barW - 2 * 24) / 3
  tiles.forEach(([label, value], index) => {
    const x = barX + index * (tileW + 24)
    rounded(ctx, x, 760, tileW, 210, 28)
    ctx.fillStyle = 'rgba(255, 255, 255, 0.05)'
    ctx.fill()
    ctx.fillStyle = '#80798f'
    ctx.font = `400 30px ${FONT}`
    ctx.fillText(label, x + 36, 826)
    ctx.fillStyle = '#f3efe9'
    fitText(ctx, value, x + 36, 916, tileW - 72, 50, 30)
  })

  // 语录：和页脚之间只放得下两行，更长的（自定义语录没有长度上限）在第二行末尾收住
  if (input.quote) {
    ctx.fillStyle = '#b7b0bf'
    ctx.font = `400 40px ${FONT}`
    clipLines(ctx, t('card.quoteWrap', { quote: input.quote }), barW, 2).forEach((line, index) =>
      ctx.fillText(line, barX, 1100 + index * 60),
    )
  }

  // 页脚
  ctx.fillStyle = '#80798f'
  ctx.font = `400 30px ${FONT}`
  ctx.fillText(t('card.footer'), 84, HEIGHT - 84)

  return new Promise((resolve) => canvas.toBlob(resolve, 'image/png'))
}

/** 量字宽、写字用的最小接口：真画笔满足它，测试里可以传一个按字符数算宽度的假画笔 */
export interface Brush {
  measureText(text: string): TextMetrics
}

function measure(ctx: CanvasRenderingContext2D, text: string, font: string): number {
  ctx.font = font
  return ctx.measureText(text).width
}

/** 按字符断行（中英文混排都够用），返回每一行 */
function wrapLines(brush: Brush, text: string, maxWidth: number): string[] {
  const lines: string[] = []
  let line = ''
  for (const ch of Array.from(text)) {
    if (line && brush.measureText(line + ch).width > maxWidth) {
      lines.push(line)
      line = ch
    } else {
      line += ch
    }
  }
  if (line) lines.push(line)
  return lines
}

/**
 * 断行后最多留 maxLines 行；还有多的，最后一行删到放得下一个省略号为止。
 * 这是整张卡片的兜底：不管文字多长，都写不出它的格子。
 */
export function clipLines(brush: Brush, text: string, maxWidth: number, maxLines: number): string[] {
  const all = wrapLines(brush, text, maxWidth)
  const lines = all.slice(0, maxLines)
  if (all.length > maxLines) {
    let kept = lines[maxLines - 1]
    while (kept.length > 1 && brush.measureText(`${kept}…`).width > maxWidth) {
      kept = Array.from(kept).slice(0, -1).join('')
    }
    lines[maxLines - 1] = `${kept}…`
  }
  return lines
}

/**
 * 在宽 maxWidth 的格子里写一个值，底边对齐到 baseline：
 * 先缩小字号，缩到 minSize 还放不下再折成最多 maxLines 行，仍有多的最后一行以省略号收尾。
 * 无论怎么长都不会写出格子。
 */
function fitText(
  ctx: CanvasRenderingContext2D,
  text: string,
  x: number,
  baseline: number,
  maxWidth: number,
  size: number,
  minSize: number,
  maxLines = 2,
): void {
  const font = (fontSize: number) => `600 ${fontSize}px ${FONT}`
  let fontSize = size
  while (fontSize > minSize && measure(ctx, text, font(fontSize)) > maxWidth) fontSize -= 2
  ctx.font = font(fontSize)
  const lines = clipLines(ctx, text, maxWidth, maxLines)
  const lineHeight = Math.round(fontSize * 1.25)
  lines.forEach((line, index) => ctx.fillText(line, x, baseline - (lines.length - 1 - index) * lineHeight))
}
