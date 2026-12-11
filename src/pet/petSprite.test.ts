import { afterEach, expect, it, vi } from 'vitest'

import { PET_CHARACTERS } from '../api/types'
import { PetSpriteRenderer } from './petSprite'

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

it.each(PET_CHARACTERS)('%s 绘制双手，靠近时伸手，摸头时抬起双手', async (character) => {
  const points: { x: number; y: number }[] = []
  let position = { x: 0, y: 0 }
  let frame: FrameRequestCallback | undefined
  let now = performance.now()
  vi.spyOn(performance, 'now').mockImplementation(() => now)
  vi.stubGlobal('window', { devicePixelRatio: 1 })
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
    frame = callback
    return 1
  })
  vi.stubGlobal('cancelAnimationFrame', vi.fn())
  vi.stubGlobal('Image', class {
    readonly complete = true
    readonly naturalWidth = 224
    async decode() {}
  })

  const gradient = { addColorStop() {} }
  const noop = () => {}
  const context = new Proxy({
    fillStyle: '',
    translate(x: number, y: number) { position = { x, y } },
    ellipse() {
      if (context.fillStyle === '#fde7df') points.push(position)
    },
    createLinearGradient: () => gradient,
    createRadialGradient: () => gradient,
    getImageData: () => ({ data: new Uint8ClampedArray(224 * 278 * 4).fill(255) }),
  }, {
    get(target, key) {
      return Reflect.has(target, key) ? Reflect.get(target, key) : noop
    },
  })
  const canvas = { width: 224, height: 278, clientWidth: 224, clientHeight: 278, getContext: () => context }
  vi.stubGlobal('document', { createElement: () => ({ ...canvas }) })
  const pet = new PetSpriteRenderer(canvas as unknown as HTMLCanvasElement, character)
  const advance = () => {
    points.length = 0
    now += 90
    frame?.(now)
    return points.slice()
  }

  try {
    expect(await pet.start()).toBe(true)
    const idle = advance()
    expect(idle).toHaveLength(2)
    expect(idle[0].x).toBeLessThan(idle[1].x)

    pet.setCursor(35, 187)
    const reaching = advance()
    expect(reaching[0].x).toBeLessThan(idle[0].x - 12)

    pet.tap(112, 85)
    const happy = advance()
    expect(happy).toHaveLength(2)
    expect(happy[0].y).toBeLessThan(idle[0].y - 10)
    expect(happy[1].y).toBeLessThan(idle[1].y - 10)
  } finally {
    pet.dispose()
  }
})
