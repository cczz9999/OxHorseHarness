// 今日战绩分享卡：用 Canvas 画一张 1080×1350 的图，保存或分享都用得上。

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
  equivalentText: string
  quote: string | null
}

const WIDTH = 1080
const HEIGHT = 1350
const FONT = '"Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", "Segoe UI", sans-serif'
const NUM = '"Bahnschrift", "Segoe UI", "Microsoft YaHei UI", sans-serif'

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
  ctx.fillText('牛马搭子 · 今日战绩', 84, 124)
  ctx.fillStyle = '#9b94a6'
  ctx.font = `400 34px ${FONT}`
  ctx.fillText(`${input.date}  ${input.weekday}  ·  ${input.stateText}`, 84, 180)

  // 金额
  const amountSize = input.amount.length > 9 ? 168 : 200
  ctx.textAlign = 'right'
  ctx.font = `600 ${amountSize}px ${NUM}`
  const amountWidth = ctx.measureText(input.amount).width
  ctx.fillStyle = '#f5c24b'
  ctx.fillText(input.amount, WIDTH - 84, 460)
  ctx.textAlign = 'left'
  ctx.font = `600 84px ${FONT}`
  ctx.fillStyle = '#b7b0bf'
  ctx.fillText(input.currency, WIDTH - 84 - amountWidth - ctx.measureText(input.currency).width - 12, 460)

  ctx.fillStyle = '#9b94a6'
  ctx.font = `400 34px ${FONT}`
  ctx.fillText(input.targetText, WIDTH - 84 - (amountWidth > 600 ? amountWidth : 600), 530)

  // 进度
  const barX = 84
  const barW = WIDTH - 168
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
    ['本月累计', input.monthText],
    ['加班', input.overtimeText],
    ['相当于', input.equivalentText],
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
    ctx.font = `600 ${value.length > 9 ? 40 : 50}px ${FONT}`
    ctx.fillText(value.slice(0, 14), x + 36, 916)
  })

  // 语录
  if (input.quote) {
    ctx.fillStyle = '#b7b0bf'
    ctx.font = `400 40px ${FONT}`
    wrap(ctx, `「${input.quote}」`, 84, 1100, barW, 60)
  }

  // 页脚
  ctx.fillStyle = '#80798f'
  ctx.font = `400 30px ${FONT}`
  ctx.fillText('牛马搭子 OxHorseHarness · 看清每一秒的价值', 84, HEIGHT - 84)

  return new Promise((resolve) => canvas.toBlob(resolve, 'image/png'))
}

function wrap(ctx: CanvasRenderingContext2D, text: string, x: number, y: number, width: number, lineHeight: number): void {
  let line = ''
  let cursor = y
  for (const ch of Array.from(text)) {
    if (ctx.measureText(line + ch).width > width) {
      ctx.fillText(line, x, cursor)
      line = ch
      cursor += lineHeight
    } else {
      line += ch
    }
  }
  if (line) ctx.fillText(line, x, cursor)
}
