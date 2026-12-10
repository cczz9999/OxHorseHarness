// 主面板内的轻提示（保存失败、操作成功等）。系统级的提醒走独立的气泡窗口。
import { defineStore } from 'pinia'
import { ref } from 'vue'

export type FeedbackKind = 'info' | 'success' | 'error'

export interface Feedback {
  id: number
  text: string
  kind: FeedbackKind
}

export const useFeedbackStore = defineStore('feedback', () => {
  const items = ref<Feedback[]>([])
  let seq = 0

  function push(text: string, kind: FeedbackKind = 'info') {
    const id = ++seq
    items.value.push({ id, text, kind })
    // 同屏最多三条
    if (items.value.length > 3) items.value.shift()
    window.setTimeout(() => dismiss(id), kind === 'error' ? 6000 : 3200)
  }

  function dismiss(id: number) {
    items.value = items.value.filter((item) => item.id !== id)
  }

  return { items, push, dismiss }
})
