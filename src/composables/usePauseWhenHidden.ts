// 窗口被收起来（hide()）之后 WebView 并不知道：页面的 visibilityState 不变，CSS 动画照常逐帧跑。
// 高刷新率的屏幕上，一个看不见的面板光为了"呼吸的小圆点"就能占掉一个核的百分之十几，再带上 GPU 进程。
// 所以窗口看不见时在 <html> 上做个记号，全局样式（base.css）看到记号就把动画全部暂停。
import { watch, type Ref } from 'vue'

/** 记号的名字，base.css 里有对应的规则 */
export const HIDDEN_MARK = 'window-hidden'

/** 给 <html> 打上或去掉"窗口已隐藏"的记号 */
export function markWindowHidden(hidden: boolean): void {
  document.documentElement.classList.toggle(HIDDEN_MARK, hidden)
}

/** 窗口看得见的状态一变，就跟着打记号或去掉记号；一开始先按当前状态打一次 */
export function usePauseWhenHidden(visible: Ref<boolean>): void {
  watch(visible, (on) => markWindowHidden(!on), { immediate: true, flush: 'sync' })
}
