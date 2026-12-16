<script setup lang="ts">
// 悬浮卡片的图片 / 视频背景。
//
// 视频不能直接用 <video> 显示：透明窗口里视频走独立的硬件合成层，不支持透明，
// 圆角外面会被填成黑色。这里改为在后台解码、逐帧画到 canvas 上——
// canvas 能被正常裁切并保留透明，圆角外面就是真正的"透明"。
//
// 省电：重画跟着视频自己的帧走（视频没出新帧就不动），`paused` 时视频直接停住。
import { onBeforeUnmount, onMounted, useTemplateRef, watch } from 'vue'

const { kind, src, radius = 'var(--radius-lg)', paused = false } = defineProps<{
  kind: 'image' | 'video'
  src: string
  radius?: string
  /** 暂停：视频停住、不再重画。窗口被隐藏、或者不在计薪的时段用得上 */
  paused?: boolean
}>()

const host = useTemplateRef<HTMLElement>('host')
const canvas = useTemplateRef<HTMLCanvasElement>('canvas')

let video: HTMLVideoElement | null = null
let frame = 0
let videoFrame = 0
let drawnAt = -1
let observer: ResizeObserver | null = null

/** canvas 按设备像素比铺满容器 */
function fit() {
  const el = host.value
  const c = canvas.value
  if (!el || !c) return
  const ratio = window.devicePixelRatio || 1
  const width = Math.max(1, Math.round(el.clientWidth * ratio))
  const height = Math.max(1, Math.round(el.clientHeight * ratio))
  if (c.width !== width || c.height !== height) {
    c.width = width
    c.height = height
    drawnAt = -1
  }
}

/** object-fit: cover 的等价画法：等比放大到铺满，居中裁掉多余部分 */
function draw() {
  const c = canvas.value
  const ctx = c?.getContext('2d')
  if (!c || !ctx || !video || !video.videoWidth) return
  // 只在视频播到新的一帧时重画
  if (video.currentTime === drawnAt) return
  drawnAt = video.currentTime
  const scale = Math.max(c.width / video.videoWidth, c.height / video.videoHeight)
  const sw = c.width / scale
  const sh = c.height / scale
  ctx.drawImage(
    video,
    (video.videoWidth - sw) / 2,
    (video.videoHeight - sh) / 2,
    sw,
    sh,
    0,
    0,
    c.width,
    c.height,
  )
}

/** 按容器尺寸对齐画布，然后画上当前这一帧 */
function paint() {
  fit()
  draw()
}

/**
 * 安排下一次重画。有 requestVideoFrameCallback 就跟着视频自己的帧走：
 * 视频没出新帧（或者被暂停）时不会有任何唤醒；老环境退回每帧一次。
 */
function schedule() {
  if (!video) return
  if (typeof video.requestVideoFrameCallback === 'function') {
    videoFrame = video.requestVideoFrameCallback(() => {
      fit()
      draw()
      schedule()
    })
    return
  }
  frame = requestAnimationFrame(() => {
    fit()
    draw()
    schedule()
  })
}

function stopLoop() {
  cancelAnimationFrame(frame)
  if (video && videoFrame) video.cancelVideoFrameCallback(videoFrame)
  videoFrame = 0
}

function startVideo(source: string) {
  stopVideo()
  drawnAt = -1
  const el = document.createElement('video')
  el.muted = true
  el.loop = true
  el.playsInline = true
  el.preload = 'auto'
  el.src = source
  video = el
  // 第一帧到了就画上去：暂停着的视频不会有"下一帧"，不在这里画的话卡片上一直是空的
  el.addEventListener('loadeddata', paint, { once: true })
  fit()
  draw()
  schedule()
  // 静音视频可以自动播放；失败就保持卡片原本的底色
  if (!paused) el.play().catch(() => {})
}

function stopVideo() {
  stopLoop()
  if (!video) return
  video.pause()
  video.removeAttribute('src')
  video.load()
  video = null
}

// 解构出来的 props 要用 getter 传给 watch，才跟得上变化
watch(
  () => paused,
  (value) => {
    if (!video) return
    if (value) video.pause()
    else video.play().catch(() => {})
  },
)

// 同理用 getter：换了背景文件、或者在图片和视频之间切换时要重新加载
watch([() => kind, () => src], ([nextKind, nextSrc]) => {
  if (nextKind === 'video' && nextSrc) startVideo(nextSrc)
  else stopVideo()
})

onMounted(() => {
  if (kind === 'video' && src) startVideo(src)
  // 容器变了尺寸就跟着重画一次：视频暂停时不会再来新帧，不能等下一次重画
  observer = new ResizeObserver(paint)
  if (host.value) observer.observe(host.value)
})

onBeforeUnmount(() => {
  observer?.disconnect()
  stopVideo()
})
</script>

<template>
  <div ref="host" class="media" :style="{ borderRadius: radius }">
    <canvas v-if="kind === 'video'" ref="canvas" class="media__surface" />
    <img v-else class="media__surface media__img" :src="src" alt="" draggable="false" />
  </div>
</template>

<style scoped>
.media {
  position: absolute;
  inset: 0;
  overflow: hidden;
  pointer-events: none;
}

.media__surface {
  display: block;
  width: 100%;
  height: 100%;
}

.media__img {
  object-fit: cover;
}
</style>
