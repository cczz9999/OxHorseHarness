<script setup lang="ts">
// 庆祝动画窗口：下班、发薪日、里程碑达成时的全屏金币雨。
// 窗口本身点击穿透，动画再热闹也不会挡住用户操作。
import { onBeforeUnmount, onMounted, ref } from 'vue'

import { api, isTauri } from '../api'

type Shape = 'coin' | 'packet' | 'star'

interface Particle {
  x: number
  y: number
  vx: number
  vy: number
  rot: number
  vr: number
  spin: number
  size: number
  shape: Shape
  seed: number
}

const DURATION = 6000
/** 最后这段时间不再补充新的，让画面自然落空 */
const TAIL = 1600
const FONT = '"Bahnschrift", "Segoe UI", "Microsoft YaHei UI", sans-serif'

const canvas = ref<HTMLCanvasElement | null>(null)

let particles: Particle[] = []
let raf = 0
let startedAt = 0
let last = 0
let stop: (() => void) | null = null

function resize(): void {
  const el = canvas.value
  if (!el) return
  el.width = Math.floor(window.innerWidth * window.devicePixelRatio)
  el.height = Math.floor(window.innerHeight * window.devicePixelRatio)
}

function make(width: number, height: number, shape: Shape, fromTop: boolean): Particle {
  return {
    x: Math.random() * width,
    y: fromTop ? -40 - Math.random() * height * 0.8 : -30,
    vx: (Math.random() - 0.5) * 50,
    vy: 110 + Math.random() * 240,
    rot: Math.random() * Math.PI * 2,
    vr: (Math.random() - 0.5) * 5,
    spin: Math.random() * Math.PI * 2,
    size: 9 + Math.random() * 13,
    shape,
    seed: Math.random() * 1000,
  }
}

function play(kind: string): void {
  const width = window.innerWidth
  const height = window.innerHeight
  const count = kind === 'milestone' ? 60 : 100
  const pick = (index: number): Shape =>
    kind === 'payday' && index % 3 === 0
      ? 'packet'
      : kind === 'milestone' && index % 2 === 0
        ? 'star'
        : 'coin'
  particles = Array.from({ length: count }, (_, index) => {
    const particle = make(width, height, pick(index), true)
    if (index < count / 4) particle.y = -Math.random() * 24
    return particle
  })
  startedAt = performance.now()
  last = startedAt
  cancelAnimationFrame(raf)
  raf = requestAnimationFrame(frame)
}

function frame(now: number): void {
  const el = canvas.value
  const ctx = el?.getContext('2d')
  if (!el || !ctx) return
  const width = window.innerWidth
  const height = window.innerHeight
  const dt = Math.min(0.05, (now - last) / 1000 || 0.016)
  const age = now - startedAt
  last = now

  ctx.setTransform(window.devicePixelRatio, 0, 0, window.devicePixelRatio, 0, 0)
  ctx.clearRect(0, 0, width, height)

  const left = DURATION - age
  const alpha = left < 800 ? Math.max(0, left / 800) : 1
  const refilling = left > TAIL

  for (const p of particles) {
    p.vy += 260 * dt
    p.vx += Math.sin(now / 420 + p.seed) * 22 * dt
    p.x += p.vx * dt
    p.y += p.vy * dt
    p.rot += p.vr * dt
    p.spin += dt * 7
    if (p.y > height + 40) {
      // 还没到收尾就回到顶部继续下，营造"下不完"的感觉
      if (refilling) Object.assign(p, make(width, height, p.shape, false))
      else continue
    }
    draw(ctx, p, alpha)
  }

  if (age >= DURATION) {
    particles = []
    void api.celebrateDone().catch(() => {})
    return
  }
  raf = requestAnimationFrame(frame)
}

function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number): void {
  ctx.beginPath()
  ctx.moveTo(x + r, y)
  ctx.arcTo(x + w, y, x + w, y + h, r)
  ctx.arcTo(x + w, y + h, x, y + h, r)
  ctx.arcTo(x, y + h, x, y, r)
  ctx.arcTo(x, y, x + w, y, r)
  ctx.closePath()
}

function draw(ctx: CanvasRenderingContext2D, p: Particle, alpha: number): void {
  ctx.save()
  ctx.globalAlpha = alpha
  ctx.translate(p.x, p.y)
  ctx.rotate(p.rot)

  if (p.shape === 'coin') {
    // 用横向压扁模拟硬币翻转
    const squash = Math.abs(Math.cos(p.spin)) * 0.85 + 0.15
    ctx.scale(squash, 1)
    const gradient = ctx.createLinearGradient(-p.size, -p.size, p.size, p.size)
    gradient.addColorStop(0, '#FFE08A')
    gradient.addColorStop(1, '#D9891C')
    ctx.fillStyle = gradient
    ctx.beginPath()
    ctx.arc(0, 0, p.size, 0, Math.PI * 2)
    ctx.fill()
    ctx.strokeStyle = 'rgba(120, 70, 0, 0.45)'
    ctx.lineWidth = Math.max(1, p.size * 0.1)
    ctx.beginPath()
    ctx.arc(0, 0, p.size * 0.68, 0, Math.PI * 2)
    ctx.stroke()
    if (squash > 0.55) {
      ctx.fillStyle = '#7A4A05'
      ctx.font = `700 ${p.size * 1.05}px ${FONT}`
      ctx.textAlign = 'center'
      ctx.textBaseline = 'middle'
      ctx.fillText('¥', 0, p.size * 0.08)
    }
  } else if (p.shape === 'packet') {
    const w = p.size * 1.45
    const h = p.size * 2.05
    ctx.fillStyle = '#C93B3B'
    roundRect(ctx, -w / 2, -h / 2, w, h, p.size * 0.3)
    ctx.fill()
    ctx.fillStyle = '#F5B942'
    ctx.beginPath()
    ctx.arc(0, -h * 0.06, p.size * 0.42, 0, Math.PI * 2)
    ctx.fill()
  } else {
    ctx.fillStyle = '#FFD873'
    ctx.beginPath()
    for (let i = 0; i < 10; i++) {
      const radius = i % 2 === 0 ? p.size * 0.95 : p.size * 0.42
      const angle = (i * Math.PI) / 5 - Math.PI / 2
      ctx.lineTo(Math.cos(angle) * radius, Math.sin(angle) * radius)
    }
    ctx.closePath()
    ctx.fill()
  }

  ctx.restore()
}

onMounted(async () => {
  resize()
  window.addEventListener('resize', resize)
  stop = await api.onCelebrate(play)
  await api.celebrateReady().catch(() => {})
  if (!isTauri) play('offwork')
})

onBeforeUnmount(() => {
  cancelAnimationFrame(raf)
  window.removeEventListener('resize', resize)
  stop?.()
})
</script>

<template>
  <canvas ref="canvas" class="celebrate" />
</template>

<style scoped>
.celebrate {
  display: block;
  width: 100%;
  height: 100%;
}
</style>
