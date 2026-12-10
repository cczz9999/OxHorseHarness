/**
 * 界面溢出自检，只在浏览器预览里用（不进安装包）。
 *
 * 找出内容伸出自己盒子、被裁掉、被省略号截断的元素：画上红框、打印到控制台，
 * 结果同时放在 window.__oxhorseOverflow 里，方便脚本读取。
 * 预览地址加上 &stress=1（极端数据）或 &audit=1 时自动启动，见 mock.ts。
 */
export interface OverflowFinding {
  /** overflow = 伸到盒子外面；clipped = 被裁掉看不全；ellipsized = 被省略号截断；hscroll = 出现横向滚动 */
  kind: 'overflow' | 'clipped' | 'ellipsized' | 'hscroll'
  /** 从外到内的位置，如 "panel > wishes > eq > input" */
  path: string
  /** 元素里的文字（截短） */
  text: string
  /** 内容尺寸 / 盒子尺寸 */
  size: string
  /** 伸出了所在容器的可视范围（被裁掉，或者把容器撑出了横向滚动） */
  outside: boolean
}

interface Hit {
  el: HTMLElement
  kind: OverflowFinding['kind']
  size: string
}

const OVERLAY_ID = 'overflow-audit-overlay'
/** 设计上就是裁剪的元素：滚动数字把 0–9 叠在一列里，只露出一位 */
const BY_DESIGN = '.odometer'
const SKIP = `#${OVERLAY_ID}, .sr-only, ${BY_DESIGN}`
const COLORS: Record<OverflowFinding['kind'], string> = {
  overflow: '#ff3b30',
  clipped: '#ff9500',
  ellipsized: '#ffd60a',
  hscroll: '#ff2d92',
}

/** 容差：亚像素舍入带来的 1px 以内差异不算溢出 */
const TOLERANCE = 1

const brief = (el: HTMLElement): string =>
  (el.textContent ?? '').replace(/\s+/g, ' ').trim().slice(0, 30)

function clips(value: string): boolean {
  return value === 'hidden' || value === 'clip'
}

function nameOf(el: Element): string {
  const classes = [...el.classList].filter((name) => !name.startsWith('is-')).slice(0, 2)
  return el.tagName.toLowerCase() + classes.map((name) => `.${name}`).join('')
}

function pathOf(el: Element): string {
  const chain: string[] = []
  for (let node: Element | null = el; node && node.id !== 'app'; node = node.parentElement) {
    chain.unshift(nameOf(node))
    if (chain.length === 4) break
  }
  return chain.join(' > ')
}

/** 一组元素里只留最里层的：外面的是被里面撑开的 */
function innermost(list: HTMLElement[]): HTMLElement[] {
  return list.filter((el) => !list.some((other) => other !== el && el.contains(other)))
}

function scan(): Hit[] {
  const own: Hit[] = []
  const edges: Hit[] = []
  for (const el of document.querySelectorAll<HTMLElement>('body *')) {
    if (el.closest(SKIP)) continue
    const style = getComputedStyle(el)
    if (style.display === 'none' || style.visibility === 'hidden') continue

    if (el.clientWidth > 0 && el.scrollWidth > el.clientWidth + TOLERANCE) {
      const kind: OverflowFinding['kind'] = clips(style.overflowX)
        ? style.textOverflow === 'ellipsis'
          ? 'ellipsized'
          : 'clipped'
        : style.overflowX === 'visible'
          ? 'overflow'
          : 'hscroll'
      // 会裁掉或滚动的盒子是看得见的症状，总是报出来；不裁的只报最里层，外面的容器是被它撑开的
      ;(kind === 'overflow' ? own : edges).push({ el, kind, size: `宽 ${el.scrollWidth}/${el.clientWidth}` })
    }
    // 纵向：只报"被裁掉看不全"的；可滚动和自然撑高都是正常表现
    if (el.clientHeight > 0 && el.scrollHeight > el.clientHeight + TOLERANCE && clips(style.overflowY)) {
      edges.push({ el, kind: 'clipped', size: `高 ${el.scrollHeight}/${el.clientHeight}` })
    }
  }
  const inner = new Set(innermost(own.map((hit) => hit.el)))
  return [...edges, ...own.filter((hit) => inner.has(hit.el))]
}

/** 一块内容再怎么挤也至少需要的宽度（以及它此刻的实际宽度） */
export interface WidthNeed {
  path: string
  text: string
  /** 最小内容宽度 */
  min: number
  /** 此刻的实际宽度 */
  now: number
}

/**
 * 是谁把 `box` 撑宽的：把下级逐个临时缩到"最小内容宽度"再量，量完立刻恢复。
 * 最小内容宽度超过 `box` 的，就是再怎么挤也放不下的那几块。会触发重排，只在排查时按需调用。
 */
export function widestInside(box: HTMLElement, depth = 4): WidthNeed[] {
  const rows: WidthNeed[] = []
  const walk = (el: HTMLElement, level: number): void => {
    if (level > depth) return
    for (const child of el.children) {
      const node = child as HTMLElement
      if (node.closest(SKIP)) continue
      const style = getComputedStyle(node)
      const now = node.getBoundingClientRect().width
      if (!now || style.display.startsWith('inline') || style.position === 'absolute') continue
      const inline = node.style.width
      node.style.width = 'min-content'
      const min = node.getBoundingClientRect().width
      if (inline) node.style.width = inline
      else node.style.removeProperty('width')
      if (min > box.clientWidth + TOLERANCE) {
        rows.push({ path: pathOf(node), text: brief(node), min: Math.round(min), now: Math.round(now) })
      }
      walk(node, level + 1)
    }
  }
  walk(box, 1)
  return rows.sort((a, b) => b.min - a.min).slice(0, 12)
}

/**
 * 是否伸出了所在容器的可视范围（横向）：以最近的那个会裁剪或滚动的祖先为界。
 * 纵向不算——内容在滚动区折叠线以下、滚一下就能看到，是正常的。
 */
function isOutside(el: Element): boolean {
  let left = 0
  let right = window.innerWidth
  for (let node = el.parentElement; node; node = node.parentElement) {
    if (getComputedStyle(node).overflowX !== 'visible') {
      const rect = node.getBoundingClientRect()
      left = Math.max(left, rect.left)
      right = Math.min(right, rect.right)
      break
    }
  }
  const rect = el.getBoundingClientRect()
  return rect.left < left - TOLERANCE || rect.right > right + TOLERANCE
}

function toFindings(hits: Hit[]): OverflowFinding[] {
  return hits.map(({ el, kind, size }) => ({
    kind,
    path: pathOf(el),
    text: brief(el),
    size,
    outside: isOutside(el),
  }))
}

/** 扫描整个页面，返回有问题的元素 */
export function findOverflow(): OverflowFinding[] {
  return toFindings(scan())
}

function draw(hits: Hit[]): void {
  document.getElementById(OVERLAY_ID)?.remove()
  if (!hits.length) return
  const overlay = document.createElement('div')
  overlay.id = OVERLAY_ID
  overlay.style.cssText = 'position:fixed;inset:0;z-index:2147483647;pointer-events:none;'
  for (const { el, kind } of hits) {
    const rect = el.getBoundingClientRect()
    const box = document.createElement('div')
    box.style.cssText =
      `position:fixed;left:${rect.left - 1}px;top:${rect.top - 1}px;` +
      `width:${rect.width}px;height:${rect.height}px;border:2px solid ${COLORS[kind]};border-radius:3px;`
    overlay.append(box)
  }
  document.body.append(overlay)
}

/** 启动定时自检；返回停止函数 */
export function startOverflowAudit(intervalMs = 400): () => void {
  let last = ''
  let timer = 0
  const tick = (): void => {
    const hits = scan()
    const findings = toFindings(hits)
    ;(window as unknown as { __oxhorseOverflow?: OverflowFinding[] }).__oxhorseOverflow = findings
    const signature = JSON.stringify(findings)
    if (signature !== last) {
      last = signature
      console.info(`[溢出自检] ${findings.length} 处`, findings)
    }
    draw(hits)
  }
  document.fonts.ready.then(() => {
    tick()
    timer = window.setInterval(tick, intervalMs)
  })
  return () => {
    window.clearInterval(timer)
    document.getElementById(OVERLAY_ID)?.remove()
  }
}
