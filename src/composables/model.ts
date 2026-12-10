// 可写的 computed：把 store 里的一个字段包装成 v-model 可用的 ref。
import { computed } from 'vue'

export function model<T>(get: () => T, set: (value: T) => void) {
  return computed({ get, set })
}
