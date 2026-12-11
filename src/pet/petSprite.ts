import type { PetCharacter } from '../api/types'
import { PET_APPEARANCES, type PetFace } from './petAppearances'
import type { PetMood } from './petTypes'
import { PetStrokes } from './petStrokes'

/** 素材原生尺寸（大肥鱼 224×278） */
const NATIVE_W = 224
const NATIVE_H = 278

/** 眨眼持续多久（毫秒） */
const BLINK_MS = 110
/** 两次眨眼之间的间隔区间（毫秒） */
const BLINK_GAP: readonly [number, number] = [2400, 5200]

/**
 * 视线偏移的除数（素材原生像素）。
 *
 * KuroCat 用的是世界像素 21 / 29，它的精灵宽 262；换算到素材原生像素就是 18 / 25。
 * 用原生像素算，窗口无论多大，"光标离多远眼睛就转满"的比例都和 KuroCat 一致。
 */
const GAZE_DIV_X = 18
const GAZE_DIV_Y = 25
/** 视线偏移上限（素材原生像素） */
const GAZE_MAX_X = 4.6
const GAZE_MAX_Y = 4.3
/** 视线跟随的平滑速率（每秒）：有目标时快，没目标时慢 */
const GAZE_RATE = 20
const GAZE_RATE_IDLE = 8.5

/** 刘海回贴的裁剪区域（素材原生像素） */
const BANGS_CROP = { x: 60, y: 105, w: 102, h: 42 }

/**
 * KuroCat 的精灵宽 262 世界像素。
 *
 * 它的手臂尺寸全是世界像素写死的，换算到我们的画布要乘这个比例——
 * 角色多大，手臂就多大，比例不会走形。
 */
const KURO_WIDTH = 262
/** 手臂伸出的最大长度（KuroCat 的 maxMouseReach，世界像素） */
const ARM_MAX_LEN = 88
/** 触发伸手的距离阈值（画布像素）：光标靠近了才够过去 */
const REACH_RADIUS = 150

const HAPPY_THRESHOLD = 0.25

/** 点在不在脸上 */
function onFace(face: PetFace, x: number, y: number): boolean {
  const dx = (x - face.cx) / face.rx
  const dy = (y - face.cy) / face.ry
  return dx * dx + dy * dy <= 1
}

/** 这一段会不会横穿过她的脸 */
function segmentHitsFace(face: PetFace, x1: number, y1: number, x2: number, y2: number): boolean {
  const steps = 12
  for (let i = 0; i <= steps; i++) {
    const x = x1 + ((x2 - x1) * i) / steps
    const y = y1 + ((y2 - y1) * i) / steps
    if (onFace(face, x, y)) return true
  }
  return false
}

interface PetParticle {
  x: number
  y: number
  drift: number
  life: number
  icon: '💙' | '💧'
}

/** 一帧里所有绘制都要用到的几何信息 */
interface Layout {
  width: number
  height: number
  drawW: number
  drawH: number
  /** 精灵图底边中点在画布里的位置 */
  originX: number
  originY: number
  /** 总旋转角（待机摇晃 + 朝光标倾斜） */
  tilt: number
}

/**
 * 二阶阻尼弹簧：固定子步长半隐式欧拉。
 *
 * 固定子步长是关键——掉帧时 dt 变大，直接积分会把弹簧算炸。
 */
class Spring {
  private value = 0
  private velocity = 0
  private target = 0

  constructor(
    private readonly stiffness = 90,
    private readonly damping = 12,
  ) {}

  setTarget(target: number): void {
    this.target = target
  }

  step(dt: number): number {
    const SUB = 1 / 240
    let remain = Math.min(dt, 0.1)
    while (remain > 0) {
      const h = Math.min(SUB, remain)
      const force = -this.stiffness * (this.value - this.target) - this.damping * this.velocity
      this.velocity += force * h
      this.value += this.velocity * h
      remain -= h
    }
    return this.value
  }
}

/** 闭合样条（Catmull-Rom 转贝塞尔），用来裁出眼窝 */
function traceClosedSpline(
  ctx: CanvasRenderingContext2D,
  pts: ReadonlyArray<readonly [number, number]>,
): void {
  const n = pts.length
  if (n < 3) return
  ctx.beginPath()
  ctx.moveTo(pts[0][0], pts[0][1])
  for (let i = 0; i < n; i++) {
    const p0 = pts[(i - 1 + n) % n]
    const p1 = pts[i]
    const p2 = pts[(i + 1) % n]
    const p3 = pts[(i + 2) % n]
    const cp1x = p1[0] + (p2[0] - p0[0]) / 6
    const cp1y = p1[1] + (p2[1] - p0[1]) / 6
    const cp2x = p2[0] - (p3[0] - p1[0]) / 6
    const cp2y = p2[1] - (p3[1] - p1[1]) / 6
    ctx.bezierCurveTo(cp1x, cp1y, cp2x, cp2y, p2[0], p2[1])
  }
  ctx.closePath()
}

/** 画布坐标 → 素材原生像素 */
function canvasToNative(l: Layout, x: number, y: number): { x: number; y: number } {
  const dx = x - l.originX
  const dy = y - l.originY
  const c = Math.cos(-l.tilt)
  const s = Math.sin(-l.tilt)
  const lx = dx * c - dy * s
  const ly = dx * s + dy * c
  return {
    x: ((lx + l.drawW / 2) * NATIVE_W) / l.drawW,
    y: ((ly + l.drawH) * NATIVE_H) / l.drawH,
  }
}

/** 素材原生像素 → 画布坐标 */
function nativeToCanvas(l: Layout, x: number, y: number): { x: number; y: number } {
  const lx = (x / NATIVE_W) * l.drawW - l.drawW / 2
  const ly = (y / NATIVE_H) * l.drawH - l.drawH
  const c = Math.cos(l.tilt)
  const s = Math.sin(l.tilt)
  return { x: l.originX + lx * c - ly * s, y: l.originY + lx * s + ly * c }
}

export class PetSpriteRenderer {
  private readonly ctx: CanvasRenderingContext2D | null
  private readonly appearance: (typeof PET_APPEARANCES)[PetCharacter]
  private readonly eyeAnchor: { x: number; y: number }

  private sprites: Partial<Record<PetMood, HTMLImageElement>> = {}
  private mood: PetMood = 'idle'
  /** 眨眼到什么时候结束（毫秒） */
  private blinkUntil = 0
  private nextBlinkAt = 0
  private elapsed = 0
  private lastFrame = 0
  private frame = 0
  private disposed = false

  /** 呼吸用的弹簧，让起伏有惯性而不是机械的正弦 */
  private readonly breath = new Spring(70, 11)

  /** 全局光标（相对画布左上角的逻辑像素） */
  private cursorX = 0
  private cursorY = 0
  private hasCursor = false
  /** 光标是不是落在角色身上（0/1 的目标值） */
  private hoverTarget = 0
  /** 悬停程度（平滑后的 0..1） */
  private hover = 0
  /** 被点到时的弹跳量 */
  private boop = 0
  private pointerPressed = false
  private dragging = false
  private dragLift = 0
  /** 视线偏移（素材原生像素） */
  private gazeX = 0
  private gazeY = 0
  private gazeTargetX = 0
  private gazeTargetY = 0
  /** 精灵图的透明通道，用来判断光标是不是落在角色身上 */
  private alphaMask: Uint8Array | null = null
  /** 抠出来的刘海，眼睛重画完要贴回去 */
  private bangs: HTMLCanvasElement | null = null
  private bangsTried = false
  /** 两只手在画布上的位置（左右各一） */
  private hands: [
    { x: number; y: number; tx: number; ty: number },
    { x: number; y: number; tx: number; ty: number },
  ] = [
    { x: 0, y: 0, tx: 0, ty: 0 },
    { x: 0, y: 0, tx: 0, ty: 0 },
  ]
  /** 手臂刚初始化过没有：第一帧直接把手放在目标点上，别从画面外飞进来 */
  private handsReady = false

  /** 被摸的能量（0..1）：来回蹭够次数才会涨 */
  private petEnergy = 0
  private petBlush = 0
  private readonly strokes = new PetStrokes()
  private particles: PetParticle[] = []
  private nextParticleAt = 0
  /** 上一帧的绘制几何：把光标换算成素材原生坐标要用 */
  private lastLayout: Layout | null = null

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly character: PetCharacter,
  ) {
    this.ctx = canvas.getContext('2d')
    this.appearance = PET_APPEARANCES[character]
    const [left, right] = this.appearance.eyes
    this.eyeAnchor = {
      x: (left.center[0] + right.center[0]) / 2,
      y: (left.center[1] + right.center[1]) / 2,
    }
  }

  /** 载入完整的一套表情后再开始绘制。 */
  async start(): Promise<boolean> {
    if (this.disposed || !this.ctx) return false
    const urls = this.appearance.sprites
    const sprites = await Promise.all((Object.keys(urls) as PetMood[]).map(async (mood) => {
      const img = new Image()
      img.decoding = 'async'
      img.src = urls[mood]
      await img.decode()
      return [mood, img] as const
    }))
    if (this.disposed) return false

    for (const [mood, img] of sprites) this.sprites[mood] = img
    this.buildAlphaMask(this.sprites.idle!)
    this.lastFrame = performance.now()
    this.nextBlinkAt = this.lastFrame + BLINK_GAP[0]
    this.frame = requestAnimationFrame(this.tick)
    return true
  }

  /** 换表情 */
  setMood(mood: PetMood): void {
    if (mood === this.mood) return
    this.mood = mood
    this.blinkUntil = 0
    // 睁眼的表情才需要自动眨眼，闭眼 / 笑眼的表情本身就是闭着的
    this.nextBlinkAt = performance.now() + BLINK_GAP[0]
  }

  /**
   * 收到全局光标位置（相对画布左上角的逻辑像素）。
   *
   * 坐标可以超出画布：光标在屏幕别处时眼睛照样要跟着转。
   */
  setCursor(x: number, y: number, buttonDown = false): void {
    const moved = !this.hasCursor || x !== this.cursorX || y !== this.cursorY
    this.cursorX = x
    this.cursorY = y
    this.hasCursor = true
    if (buttonDown || this.pointerPressed || this.dragging) this.strokes.reset()
    else if (moved) this.trackPetting(x, y)
  }

  hitTest(x: number, y: number): 'head' | 'body' | null {
    const layout = this.lastLayout
    if (!layout) return null
    const point = canvasToNative(layout, x, y)
    if (!this.isOpaque(point)) return null
    return point.y <= this.appearance.headMaxY ? 'head' : 'body'
  }

  setPointerPressed(pressed: boolean): void {
    this.pointerPressed = pressed
    if (pressed) this.strokes.reset()
  }

  tap(x: number, y: number): void {
    const zone = this.hitTest(x, y)
    if (!zone) return
    this.boop = 1
    if (zone === 'head') this.petEnergy = Math.max(this.petEnergy, 0.72)
  }

  setDragging(dragging: boolean): void {
    if (this.dragging === dragging) return
    this.dragging = dragging
    this.strokes.reset()
    if (dragging) this.petEnergy = 0
  }

  private isOpaque({ x, y }: { x: number; y: number }): boolean {
    if (x < 0 || x >= NATIVE_W || y < 0 || y >= NATIVE_H) return false
    const alpha = this.alphaMask?.[Math.floor(y) * NATIVE_W + Math.floor(x)] ?? 0
    return alpha > 128
  }

  /** 容器尺寸变了 */
  resize(): void {
    const dpr = Math.min(window.devicePixelRatio || 1, 2)
    const width = Math.max(1, this.canvas.clientWidth)
    const height = Math.max(1, this.canvas.clientHeight)
    const targetW = Math.round(width * dpr)
    const targetH = Math.round(height * dpr)
    if (this.canvas.width !== targetW || this.canvas.height !== targetH) {
      this.canvas.width = targetW
      this.canvas.height = targetH
    }
  }

  /** 停止渲染并释放资源 */
  dispose(): void {
    this.disposed = true
    if (this.frame) cancelAnimationFrame(this.frame)
    this.frame = 0
    for (const img of Object.values(this.sprites)) {
      if (img) img.src = ''
    }
    this.sprites = {}
    this.alphaMask = null
    this.bangs = null
  }

  /** 把精灵图的透明通道抠出来：光标落在透明区域就不算"碰到她" */
  private buildAlphaMask(img: HTMLImageElement): void {
    try {
      const canvas = document.createElement('canvas')
      canvas.width = NATIVE_W
      canvas.height = NATIVE_H
      const ctx = canvas.getContext('2d', { willReadFrequently: true })
      if (!ctx) return
      ctx.drawImage(img, 0, 0, NATIVE_W, NATIVE_H)
      const data = ctx.getImageData(0, 0, NATIVE_W, NATIVE_H).data
      const mask = new Uint8Array(NATIVE_W * NATIVE_H)
      for (let i = 0; i < mask.length; i++) mask[i] = data[i * 4 + 3]
      this.alphaMask = mask
    } catch (error) {
      console.error('读取桌宠透明通道失败', this.character, error)
    }
  }

  private tick = (now: number): void => {
    if (this.disposed) return
    const dt = Math.min(0.1, (now - this.lastFrame) / 1000)
    this.lastFrame = now
    this.elapsed += dt

    this.updateBlink(now)
    this.draw(dt)

    this.frame = requestAnimationFrame(this.tick)
  }

  /** 自动眨眼 */
  private updateBlink(now: number): void {
    if (this.mood !== 'idle') return
    if (now < this.nextBlinkAt) return
    this.blinkUntil = now + BLINK_MS
    this.nextBlinkAt = now + BLINK_MS + BLINK_GAP[0] + Math.random() * (BLINK_GAP[1] - BLINK_GAP[0])
  }

  /** 当前该显示哪张图 */
  private currentMood(now: number): PetMood {
    return now < this.blinkUntil ? 'blink' : this.mood
  }

  private draw(dt: number): void {
    const ctx = this.ctx
    if (!ctx) return
    const now = performance.now()
    const mood = this.currentMood(now)

    this.resize()
    const width = this.canvas.clientWidth
    const height = this.canvas.clientHeight
    if (width < 2 || height < 2) return

    const dpr = Math.min(window.devicePixelRatio || 1, 2)
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    ctx.clearRect(0, 0, width, height)

    // 呼吸：正弦给目标值，弹簧去追，起伏就有惯性
    this.breath.setTarget(Math.sin(this.elapsed * 1.6) * 0.5 + 0.5)
    const breath = this.breath.step(dt)
    const bob = (breath - 0.5) * 4
    const sway = Math.sin(this.elapsed * 0.85) * 0.018

    // 点按后的弹跳和拖动时的抬起各自收回到静止姿势。
    this.boop = Math.max(0, this.boop - dt * 2.6)
    this.dragLift += ((this.dragging ? 1 : 0) - this.dragLift) * (1 - Math.exp(-16 * dt))

    const layout = this.layout(width, height, bob, sway)
    this.updateHover(dt, layout)
    this.updateGaze(dt, layout)
    this.updatePetting(dt)
    const happy = this.petEnergy > HAPPY_THRESHOLD
    this.updateHands(dt, layout, happy)
    // 光标换算成素材坐标要用这一帧的几何
    this.lastLayout = layout

    const spriteMood: PetMood = happy ? 'happy' : mood
    const img = this.sprites[spriteMood]
    if (!img || !img.complete || !img.naturalWidth) return

    // 手臂杆身先画（在身后）：往上摸的时候杆子会从脸上横穿过去，
    // 藏到身体后面就只剩手露在外面，像在摸头。
    this.drawArms(ctx, layout, 'behind')

    ctx.save()
    // 站在下沿，轻轻摇晃
    ctx.translate(layout.originX, layout.originY)
    ctx.rotate(layout.tilt)
    ctx.drawImage(img, -layout.drawW / 2, -layout.drawH, layout.drawW, layout.drawH)

    // 睁着眼的时候才重画眼睛：闭眼 / 笑眼的图本身就是闭着的
    if (spriteMood === 'idle') {
      ctx.save()
      ctx.translate(-layout.drawW / 2, -layout.drawH)
      ctx.scale(layout.drawW / NATIVE_W, layout.drawH / NATIVE_H)
      this.renderLiveEyes(ctx, this.gazeX, this.gazeY)
      ctx.restore()
    }

    this.renderBlush(ctx, layout)
    ctx.restore()

    // 袖口和手最后画（身前），手臂在不在身后由方向决定
    this.drawArms(ctx, layout, 'front')
    this.drawPetParticles(ctx, layout, dt, happy)
  }

  /**
   * 手该往哪儿伸。
   *
   * 分三种情况：
   * - 光标在脸上：不伸手
   * - 光标在头顶：避免伸手挡住脸，摸头后双手抬起
   * - 光标在身上别处：离光标近的那只手去够，另一只垂在身侧
   *
   * 光标离得太远就都收回来——不然手臂会朝着屏幕角落乱指。
   */
  private updateHands(dt: number, layout: Layout, happy: boolean): void {
    const { arms, face } = this.appearance
    const [left, right] = arms.shoulders
    const shL = nativeToCanvas(layout, ...left)
    const shR = nativeToCanvas(layout, ...right)
    const k = layout.drawW * arms.scale / KURO_WIDTH

    const dL = this.hasCursor ? Math.hypot(this.cursorX - shL.x, this.cursorY - shL.y) : Infinity
    const dR = this.hasCursor ? Math.hypot(this.cursorX - shR.x, this.cursorY - shR.y) : Infinity
    // 光标落在脸上就不伸手：手搁在脸上太奇怪了
    const cn = this.hasCursor ? canvasToNative(layout, this.cursorX, this.cursorY) : null
    const onHerFace = cn ? onFace(face, cn.x, cn.y) : false
    // 光标在头顶（脸以上的头顶/头饰一带）就别往上够了：
    // 手会被长度上限拦在额头上，糊一脸。双手举到头侧欢呼，还更可爱。
    const onHerHead = cn !== null && cn.y < face.cy - face.ry && Math.abs(cn.x - face.cx) < 80
    const reaching = !this.dragging && !this.pointerPressed && !onHerFace && !onHerHead && Math.min(dL, dR) < REACH_RADIUS
    const near = dL <= dR ? 0 : 1
    const far = near === 0 ? 1 : 0

    if (happy) {
      // 双手举到头侧，上下轻轻交替摆——被摸开心了
      const cheer = Math.sin(this.elapsed * 16) * 5
      this.hands[0].tx = shL.x - 14 * k
      this.hands[0].ty = shL.y + (4 + cheer) * k
      this.hands[1].tx = shR.x + 14 * k
      this.hands[1].ty = shR.y + (4 - cheer) * k
    } else {
      // 够过去的那只：目标就是光标
      if (reaching) {
        this.hands[near].tx = this.cursorX
        this.hands[near].ty = this.cursorY
      } else {
        const sh = near === 0 ? shL : shR
        this.hands[near].tx = sh.x + (near === 0 ? -15 * k : 15 * k)
        this.hands[near].ty = sh.y + 34 * k
      }
      // 另一只始终垂着
      const rest = far === 0 ? shL : shR
      this.hands[far].tx = rest.x + (far === 0 ? -15 * k : 15 * k)
      this.hands[far].ty = rest.y + 34 * k
    }

    if (!this.handsReady) {
      this.handsReady = true
      for (const h of this.hands) {
        h.x = h.tx
        h.y = h.ty
      }
      return
    }
    // 指数平滑：手要有惯性，不能像机械臂一样瞬间到位
    const lerp = 1 - Math.exp(-26 * dt)
    for (const h of this.hands) {
      h.x += (h.tx - h.x) * lerp
      h.y += (h.ty - h.y) * lerp
    }
  }

  /**
   * 画两条手臂。
   *
   * 分两层：`behind` 画杆身，`front` 画袖口和手。
   * 往上够的时候杆身挪到身后——不然它会从脸上横穿过去，
   * 藏起来就只剩一只手露在外面，看着像在摸头。
   */
  private drawArms(ctx: CanvasRenderingContext2D, layout: Layout, layer: 'behind' | 'front'): void {
    for (const [index, shoulder] of this.appearance.arms.shoulders.entries()) {
      const { x, y } = nativeToCanvas(layout, ...shoulder)
      const hand = this.hands[index]
      this.drawChubbyArm(ctx, layout, x, y, hand.x, hand.y, index === 0 ? -1 : 1, layer, shoulder)
    }
  }

  /**
   * 一条胖胖的手臂：从肩膀拉到手。
   *
   * 沿用 KuroCat 的手臂形状，肩位、袖口和尺寸取自角色配置。
   */
  private drawChubbyArm(
    ctx: CanvasRenderingContext2D,
    layout: Layout,
    sx: number,
    sy: number,
    targetX: number,
    targetY: number,
    sgn: -1 | 1,
    layer: 'behind' | 'front',
    nativeShoulder: readonly [number, number],
  ): void {
    const { arms, face } = this.appearance
    const k = layout.drawW * arms.scale / KURO_WIDTH
    const maxLen = ARM_MAX_LEN * k
    const dx = targetX - sx
    const dy = targetY - sy
    const rawLen = Math.max(1, Math.hypot(dx, dy))
    const len = Math.min(rawLen, maxLen)
    const ux = dx / rawLen
    const uy = dy / rawLen
    const px = sx + ux * len
    const py = sy + uy * len
    const nx = -uy
    const ny = ux
    const ang = Math.atan2(dy, dx)

    const rSh = 9.2 * k
    const rCuff = 12.0 * k
    const wristDist = Math.max(14 * k, len - 9 * k)
    const wx = sx + ux * wristDist
    const wy = sy + uy * wristDist
    const midX = (sx + wx) * 0.5 + nx * (sgn * 2.5 * k)
    const midY = (sy + wy) * 0.5 + ny * (sgn * 2.5 * k)

    // 手臂会不会横穿她的脸？会的话杆身挪到身体后面，
    // 只留一只手露在外面——看着像在摸头，而不是拿根棍子戳脸。
    const tip = canvasToNative(layout, px, py)
    const behind = segmentHitsFace(face, ...nativeShoulder, tip.x, tip.y)

    if (layer === 'behind' ? behind : !behind) {
      ctx.save()
      const grad = ctx.createLinearGradient(sx, sy, wx, wy)
      grad.addColorStop(0, arms.sleeve[0])
      grad.addColorStop(0.65, arms.sleeve[1])
      grad.addColorStop(1, arms.sleeve[2])

      ctx.beginPath()
      ctx.moveTo(sx + nx * rSh, sy + ny * rSh)
      ctx.quadraticCurveTo(midX + nx * 11.0 * k, midY + ny * 11.0 * k, wx + nx * rCuff, wy + ny * rCuff)
      ctx.lineTo(wx - nx * rCuff, wy - ny * rCuff)
      ctx.quadraticCurveTo(midX - nx * 11.0 * k, midY - ny * 11.0 * k, sx - nx * rSh, sy - ny * rSh)
      ctx.closePath()
      ctx.fillStyle = grad
      ctx.fill()

      ctx.beginPath()
      ctx.arc(sx, sy, rSh, 0, Math.PI * 2)
      ctx.fill()

      ctx.strokeStyle = arms.outline
      ctx.lineWidth = 2.4 * k
      ctx.lineCap = 'round'
      ctx.beginPath()
      ctx.moveTo(sx + nx * rSh, sy + ny * rSh)
      ctx.quadraticCurveTo(midX + nx * 11.0 * k, midY + ny * 11.0 * k, wx + nx * rCuff, wy + ny * rCuff)
      ctx.moveTo(sx - nx * rSh, sy - ny * rSh)
      ctx.quadraticCurveTo(midX - nx * 11.0 * k, midY - ny * 11.0 * k, wx - nx * rCuff, wy - ny * rCuff)
      ctx.stroke()

      const trimDist = Math.max(8 * k, wristDist - 5.5 * k)
      ctx.save()
      ctx.translate(sx + ux * trimDist, sy + uy * trimDist)
      ctx.rotate(ang + Math.PI / 2)
      ctx.strokeStyle = arms.trim
      ctx.lineWidth = 1.6 * k
      ctx.beginPath()
      ctx.moveTo(-rCuff + 2 * k, 0)
      ctx.lineTo(rCuff - 2 * k, 0)
      ctx.stroke()
      ctx.fillStyle = arms.button
      ctx.beginPath()
      ctx.arc(0, 0, 1.5 * k, 0, Math.PI * 2)
      ctx.fill()
      ctx.restore()
      ctx.restore()
    }

    if (layer !== 'front') return

    // 蕾丝腕
    ctx.save()
    ctx.translate(wx, wy)
    ctx.rotate(ang + Math.PI / 2)
    ctx.fillStyle = arms.cuff
    ctx.strokeStyle = arms.cuffOutline
    ctx.lineWidth = 1.8 * k
    for (let i = -2; i <= 2; i++) {
      ctx.beginPath()
      ctx.arc(i * 4.4 * k, 0, 4.7 * k, 0, Math.PI * 2)
      ctx.fill()
      ctx.stroke()
    }
    ctx.beginPath()
    ctx.ellipse(0, -0.5 * k, 10.2 * k, 3.6 * k, 0, 0, Math.PI * 2)
    ctx.fill()
    ctx.restore()

    // 圆滚滚的 chibi 手（没有拇指）
    ctx.save()
    ctx.translate(px, py)
    ctx.rotate(ang)
    ctx.fillStyle = '#fde7df'
    ctx.strokeStyle = '#3d2c35'
    ctx.lineWidth = 2.0 * k
    ctx.beginPath()
    ctx.ellipse(0, 0, 8.4 * k * (1 + this.boop * 0.14), 8.2 * k * (1 - this.boop * 0.1), 0, 0, Math.PI * 2)
    ctx.fill()
    ctx.stroke()
    ctx.fillStyle = 'rgba(255,255,255,0.72)'
    ctx.beginPath()
    ctx.arc(-2.2 * k, -2.2 * k, 2.3 * k, 0, Math.PI * 2)
    ctx.fill()
    ctx.restore()
  }

  /** 这一帧的绘制几何 */
  private layout(width: number, height: number, bob: number, sway: number): Layout {
    const scale = Math.min(width / (NATIVE_W + 8), height / (NATIVE_H + 6))
    const drawW = NATIVE_W * scale
    const drawH = NATIVE_H * scale

    // 光标在她身上时，身体朝光标那边倾一点
    let tilt = sway
    let shift = 0
    if (!this.dragging && this.hasCursor && this.hover > 0.01) {
      // 眼睛中心在画布上的横坐标（只算水平方向，倾斜量就是由它决定的）
      const anchorX = width / 2 + (this.eyeAnchor.x / NATIVE_W - 0.5) * drawW
      const dx = this.cursorX - anchorX
      tilt += Math.max(-0.07, Math.min(0.07, dx * 0.0011)) * this.hover
      shift = Math.max(-8, Math.min(8, dx * 0.05)) * this.hover
    }

    return {
      width,
      height,
      drawW,
      drawH,
      originX: width / 2 + shift,
      originY: height - drawH * 0.02 + bob - this.boop * 4 - this.dragLift * 6,
      tilt: tilt + this.dragLift * (0.035 + Math.sin(this.elapsed * 7) * 0.025),
    }
  }

  /** 光标是不是落在角色身上 */
  private updateHover(dt: number, layout: Layout): void {
    this.hoverTarget = this.hasCursor && !this.dragging &&
      this.isOpaque(canvasToNative(layout, this.cursorX, this.cursorY)) ? 1 : 0
    this.hover += (this.hoverTarget - this.hover) * (1 - Math.exp(-12 * dt))
  }

  /** 眼睛追着光标 */
  private updateGaze(dt: number, layout: Layout): void {
    if (this.hasCursor) {
      const anchor = nativeToCanvas(layout, this.eyeAnchor.x, this.eyeAnchor.y)
      const dx = this.cursorX - anchor.x
      const dy = this.cursorY - anchor.y
      // 换算回素材原生像素，除数才是那套"转满"的刻度
      const nx = (dx * NATIVE_W) / layout.drawW
      const ny = (dy * NATIVE_H) / layout.drawH
      this.gazeTargetX = Math.max(-GAZE_MAX_X, Math.min(GAZE_MAX_X, nx / GAZE_DIV_X))
      this.gazeTargetY = Math.max(-GAZE_MAX_Y, Math.min(GAZE_MAX_Y, ny / GAZE_DIV_Y))
    } else {
      this.gazeTargetX = 0
      this.gazeTargetY = 0
    }
    const rate = this.hasCursor ? GAZE_RATE : GAZE_RATE_IDLE
    const lerp = 1 - Math.exp(-rate * dt)
    this.gazeX += (this.gazeTargetX - this.gazeX) * lerp
    this.gazeY += (this.gazeTargetY - this.gazeY) * lerp
  }

  private trackPetting(x: number, y: number): void {
    const layout = this.lastLayout
    if (!layout) return
    if (!this.isOpaque(canvasToNative(layout, x, y))) {
      this.strokes.reset()
      return
    }
    const toWorld = KURO_WIDTH / layout.drawW
    const gain = this.strokes.move(x * toWorld, y * toWorld, performance.now())
    this.petEnergy = Math.min(1, this.petEnergy + gain)
  }

  private drawPetParticles(ctx: CanvasRenderingContext2D, layout: Layout, dt: number, happy: boolean): void {
    if (happy && this.elapsed >= this.nextParticleAt) {
      this.particles.push({
        x: 0.5 + (Math.random() - 0.5) * 0.28,
        y: 0.27 + Math.random() * 0.07,
        drift: (Math.random() - 0.5) * 0.12,
        life: 1,
        icon: Math.random() > 0.45 ? '💙' : '💧',
      })
      this.nextParticleAt = this.elapsed + 0.24 + Math.random() * 0.22
    }
    if (!this.particles.length) return
    ctx.save()
    ctx.font = `${Math.round(layout.drawW * 0.085)}px "Segoe UI Emoji", sans-serif`
    ctx.textAlign = 'center'
    for (const particle of this.particles) {
      particle.x += particle.drift * dt
      particle.y -= 0.24 * dt
      particle.life -= 1.35 * dt
      ctx.globalAlpha = Math.max(0, particle.life)
      ctx.fillText(particle.icon, layout.originX + (particle.x - 0.5) * layout.drawW, layout.originY + (particle.y - 1) * layout.drawH)
    }
    ctx.restore()
    this.particles = this.particles.filter((particle) => particle.life > 0)
  }

  /** 被摸的能量会慢慢掉下去，腮红跟着淡出 */
  private updatePetting(dt: number): void {
    // 光标还停在她身上时掉得慢，离开就掉得快
    this.petEnergy = Math.max(0, this.petEnergy - dt * (this.hoverTarget ? 0.22 : 1.15))
    const target = this.petEnergy > HAPPY_THRESHOLD ? 0.45 : 0
    this.petBlush += (target - this.petBlush) * (1 - Math.exp(-3.2 * dt))
  }

  /**
   * 用闭合样条裁出眼窝，叠渐变虹膜重画眼睛。
   *
   * 视线不动的时候整体透明，等于露出原图的眼睛；
   * 一动就淡入成"会转的"眼睛。KuroCat 就是这么做的。
   */
  private renderLiveEyes(ctx: CanvasRenderingContext2D, gazeX: number, gazeY: number): void {
    const gazeMag = Math.hypot(gazeX, gazeY)
    const alpha = Math.min(1, gazeMag / 0.55)
    if (alpha <= 0.02) return

    ctx.save()
    ctx.globalAlpha = alpha

    for (const [index, eye] of this.appearance.eyes.entries()) {
      const [ix, iy] = eye.center
      const [irx, iry] = eye.radius
      const iris = eye.iris
      ctx.save()
      traceClosedSpline(ctx, eye.outline)
      ctx.clip()

      // 1) 眼白：上缘偏冷的睫毛投影
      const scleraGrad = ctx.createLinearGradient(0, iy - 10.3, 0, iy + 8.7)
      scleraGrad.addColorStop(0.0, '#c0b4c8')
      scleraGrad.addColorStop(0.28, '#e8dce2')
      scleraGrad.addColorStop(0.58, '#f6ecf0')
      scleraGrad.addColorStop(1.0, '#faf3f5')
      ctx.fillStyle = scleraGrad
      ctx.fillRect(ix - 20, iy - 18, 40, 36)

      // 2) 虹膜
      const icx = ix + gazeX
      const icy = iy + gazeY

      ctx.fillStyle = iris.rim
      ctx.beginPath()
      ctx.ellipse(icx, icy, irx, iry, 0, 0, Math.PI * 2)
      ctx.fill()

      const irisGrad = ctx.createLinearGradient(icx, icy - iry * 0.92, icx, icy + iry * 0.92)
      irisGrad.addColorStop(0.0, iris.gradient[0])
      irisGrad.addColorStop(0.36, iris.gradient[1])
      irisGrad.addColorStop(0.66, iris.gradient[2])
      irisGrad.addColorStop(0.88, iris.gradient[3])
      irisGrad.addColorStop(1.0, iris.gradient[4])
      ctx.fillStyle = irisGrad
      ctx.beginPath()
      ctx.ellipse(icx, icy, irx * 0.91, iry * 0.91, 0, 0, Math.PI * 2)
      ctx.fill()

      ctx.fillStyle = iris.glow
      ctx.beginPath()
      ctx.ellipse(icx, icy + iry * 0.44, irx * 0.62, iry * 0.30, 0, 0, Math.PI * 2)
      ctx.fill()

      // 3) 深瞳：带一点视差，看起来更有神
      const pcx = icx + gazeX * 0.22
      const pcy = icy + gazeY * 0.22 - 0.4
      const prx = irx * 0.42
      const pry = iry * 0.46
      ctx.fillStyle = iris.pupil
      ctx.beginPath()
      ctx.ellipse(pcx, pcy, prx, pry, 0, 0, Math.PI * 2)
      ctx.fill()
      ctx.fillStyle = iris.core
      ctx.beginPath()
      ctx.ellipse(pcx, pcy, prx * 0.52, pry * 0.52, 0, 0, Math.PI * 2)
      ctx.fill()

      // 4) 上睫毛的阴影
      ctx.fillStyle = iris.shadow
      ctx.beginPath()
      ctx.ellipse(icx, icy - iry * 0.72, irx * 0.95, iry * 0.48, 0, 0, Math.PI * 2)
      ctx.fill()

      // 5) 两点星光高光
      const hlX = icx + (index === 0 ? 0.6 : -0.3)
      const hlY = icy - iry * 0.5
      ctx.fillStyle = 'rgba(244, 250, 255, 0.97)'
      ctx.beginPath()
      ctx.arc(hlX, hlY, 2.1, 0, Math.PI * 2)
      ctx.fill()

      const hl2X = icx + (index === 0 ? -3.4 : 3.4)
      const hl2Y = icy + iry * 0.3
      ctx.fillStyle = 'rgba(235, 250, 255, 0.78)'
      ctx.beginPath()
      ctx.arc(hl2X, hl2Y, 0.85, 0, Math.PI * 2)
      ctx.fill()

      ctx.restore()
    }

    // 大肥鱼的眼窝与刘海重叠，需要把刘海贴回去。
    if (this.character === 'dafeiyu') {
      const bangs = this.ensureBangs()
      if (bangs) ctx.drawImage(bangs, BANGS_CROP.x, BANGS_CROP.y)
    }

    ctx.restore()
  }

  /** 抠出刘海和两侧的头发，眼睛重画完贴回去 */
  private ensureBangs(): HTMLCanvasElement | null {
    if (this.bangsTried) return this.bangs
    const img = this.sprites.idle
    if (!img || !img.complete || img.naturalWidth <= 0) return null
    this.bangsTried = true
    try {
      const { x: cropX, y: cropY, w: cropW, h: cropH } = BANGS_CROP
      const srcCanvas = document.createElement('canvas')
      srcCanvas.width = NATIVE_W
      srcCanvas.height = NATIVE_H
      const sctx = srcCanvas.getContext('2d', { willReadFrequently: true })
      if (!sctx) return null
      sctx.drawImage(img, 0, 0, NATIVE_W, NATIVE_H)
      const idata = sctx.getImageData(cropX, cropY, cropW, cropH)
      const d = idata.data
      for (let ly = 0; ly < cropH; ly++) {
        const y = cropY + ly
        for (let lx = 0; lx < cropW; lx++) {
          const x = cropX + lx
          const idx = (ly * cropW + lx) * 4
          const r = d[idx]
          const g = d[idx + 1]
          const b = d[idx + 2]
          const a = d[idx + 3]
          // 正中间那撮 + 两侧的头发要留着，盖住眼睛的部分不要
          const inCenterBangs =
            (x >= 96 && x <= 122 && y <= 137) || (x >= 100 && x <= 118 && y <= 141)
          const inOuterHair = (x <= 69 || x >= 149) && y <= 145
          const isHairPixel =
            a > 90 && ((r < 175 && b >= r - 6) || (r < 125 && g < 120 && b < 165))
          if (!((inCenterBangs || inOuterHair) && isHairPixel)) {
            d[idx + 3] = 0
          }
        }
      }
      const out = document.createElement('canvas')
      out.width = cropW
      out.height = cropH
      const octx = out.getContext('2d', { willReadFrequently: true }) ?? out.getContext('2d')
      if (!octx) return null
      octx.putImageData(idata, 0, 0)
      this.bangs = out
      return out
    } catch (error) {
      console.error('抠刘海失败', error)
      return null
    }
  }

  /** 腮红：光标落在她身上就泛红，被摸的时候更红 */
  private renderBlush(ctx: CanvasRenderingContext2D, layout: Layout): void {
    const level = this.petBlush
    if (level <= 0.08) return
    ctx.save()
    ctx.translate(-layout.drawW / 2, -layout.drawH)
    ctx.scale(layout.drawW / NATIVE_W, layout.drawH / NATIVE_H)
    for (const [x, y] of this.appearance.cheeks) {
      const rX = 9.8 + level * 3.9
      const rY = 5.3 + level * 1.9
      const grad = ctx.createRadialGradient(x, y, 1, x, y, rX)
      grad.addColorStop(0, `rgba(255, 110, 148, ${(level * 0.46).toFixed(3)})`)
      grad.addColorStop(0.55, `rgba(255, 138, 170, ${(level * 0.22).toFixed(3)})`)
      grad.addColorStop(1, 'rgba(255, 140, 170, 0)')
      ctx.fillStyle = grad
      ctx.beginPath()
      ctx.ellipse(x, y, rX, rY, 0, 0, Math.PI * 2)
      ctx.fill()

      if (level > 0.52) {
        const lineA = Math.min(1, (level - 0.52) / 0.4) * 0.36
        ctx.strokeStyle = `rgba(235, 88, 132, ${lineA.toFixed(3)})`
        ctx.lineWidth = 1.05
        ctx.lineCap = 'round'
        ctx.beginPath()
        for (const ox of [-3.4, 0, 3.4]) {
          ctx.moveTo(x + ox - 0.9, y + 1.8)
          ctx.lineTo(x + ox + 1.0, y - 1.5)
        }
        ctx.stroke()
      }
    }
    ctx.restore()
  }
}
