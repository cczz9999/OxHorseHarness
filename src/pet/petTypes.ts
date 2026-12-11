/**
 * 桌宠的类型与状态映射。
 *
 * 桌宠是纯装饰：出任何问题都不影响金额显示，所以类型刻意做窄——
 * 只有工作状态和表情，没有别的。
 */
import type { WorkState } from '../api/types'

/** 桌宠的表情，对应每个角色的 4 张精灵图 */
export type PetMood = 'idle' | 'blink' | 'shy' | 'happy'

/** 角色身上能摸的部位，不同部位的反应不一样 */
export type PetZone = 'head' | 'ear' | 'body' | 'tail' | 'none'

/**
 * 工作状态 → 表情。
 *
 * 8 种工作状态直接复用后端 `engine/mod.rs` 里的定义，不另造一套。
 */
export const STATE_MOODS: Record<WorkState, PetMood> = {
  /** 搬砖中：睁着眼盯着屏幕 */
  working: 'idle',
  /** 上班前：跃跃欲试 */
  before: 'idle',
  /** 午休：闭眼歇一会儿 */
  lunch: 'blink',
  /** 加班：累得睁不开眼 */
  overtime: 'blink',
  /** 休息日：开心 */
  rest: 'happy',
  /** 请假：开心 */
  leave: 'happy',
  /** 下班：开心 */
  off: 'happy',
  /** 全天计薪：边摸鱼边发呆 */
  allday: 'idle',
}

/** 桌宠引擎出问题时告诉外层的原因 */
export type PetFailure = 'no-canvas' | 'load-failed'
