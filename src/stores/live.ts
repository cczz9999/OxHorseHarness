// 实时数据 store：订阅后端每秒推送的快照。
import { defineStore } from 'pinia'
import { shallowRef } from 'vue'

import { api } from '../api'
import type { Snapshot } from '../api/types'
import type { Unsubscribe } from '../api'

export const useLiveStore = defineStore('live', () => {
  const snap = shallowRef<Snapshot | null>(null)
  let stopTick: Unsubscribe | null = null

  async function start(): Promise<void> {
    if (stopTick) return
    try {
      snap.value = await api.getSnapshot()
    } catch (error) {
      console.error('读取实时数据失败', error)
    }
    stopTick = await api.onTick((next) => {
      snap.value = next
    })
  }

  function stop(): void {
    stopTick?.()
    stopTick = null
  }

  return { snap, start, stop }
})
