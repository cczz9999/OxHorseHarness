<script setup lang="ts">
// 悬浮卡片的图片 / 视频背景。
//
// 视频不能直接用 <video> 显示：透明窗口里视频走独立的硬件合成层，不支持透明，
// 圆角外面会被填成黑色。这里改为在后台解码、逐帧画到 canvas 上——
// canvas 能被正常裁切并保留透明，圆角外面就是真正的"透明"。
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'

const props = withDefaults(
  defineProps<{
    kind: 'image' | 'video'
    src: string
    radius?: string
  }>(),
  { radius: 'var(--radius-lg)' },
)

const host = ref<HTMLElement | null>(null)
const canvas = ref<HTMLCanvasElement | null>(null)

let video: HTMLVideoElement | null = null
let frame = 0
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

function loop() {
  fit()
  draw()
  frame = requestAnimationFrame(loop)
}

function startVideo(src: string) {
  stopVideo()
  drawnAt = -1
  const el = document.createElement('video')
  el.muted = true
  el.loop = true
  el.playsInline = true
  el.preload = 'auto'
  el.src = src
  video = el
  // 静音视频可以自动播放；失败就保持卡片原本的底色
  el.play().catch(() => {})
}

function stopVideo() {
  video?.pause()
  video?.removeAttribute('src')
  video?.load()
  video = null
}

watch(
  () => [props.kind, props.src] as const,
  ([kind, src]) => {
    if (kind === 'video' && src) startVideo(src)
    else stopVideo()
  },
)

onMounted(() => {
  if (props.kind === 'video' && props.src) startVideo(props.src)
  observer = new ResizeObserver(fit)
  if (host.value) observer.observe(host.value)
  frame = requestAnimationFrame(loop)
})

onBeforeUnmount(() => {
  cancelAnimationFrame(frame)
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
