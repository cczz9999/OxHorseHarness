/**
 * 前端与 Rust 后端之间的唯一通道。
 *
 * 在 Tauri 里走 IPC；在浏览器里预览界面时自动切到假后端（mock），
 * 所以组件只需要调用这里的方法，不用关心运行在哪里。
 *
 * 事件订阅统一是 `async` 的：必须等订阅真正建立之后再告诉后端"我准备好了"，
 * 否则后端紧接着推来的第一条事件会丢。
 */
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { open, save } from '@tauri-apps/plugin-dialog'

import type {
  AppInfo,
  AppUsage,
  DayRecord,
  DayOverride,
  Form,
  HideMode,
  ImportSummary,
  ManualMode,
  PaidFish,
  PeriodBriefs,
  ReleaseInfo,
  SalarySummary,
  Settings,
  Snapshot,
  SyncResult,
  ToastMsg,
  UpdateProgress,
} from './types'

export type Unsubscribe = () => void

interface PetCursor {
  x: number
  y: number
  primaryDown: boolean
  secondaryDown: boolean
}

/** 是否运行在 Tauri 桌面壳里 */
export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

type MockModule = typeof import('./mock')

let mockLoading: Promise<MockModule> | null = null

/**
 * 浏览器预览用的假后端。按需加载：只有不在桌面壳里时才会去取，
 * 所以这部分代码不会出现在正式安装包里。
 */
function loadMock(): Promise<MockModule> {
  mockLoading ??= import('./mock')
  return mockLoading
}

function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauri) return loadMock().then((mock) => mock.mockInvoke<T>(cmd, args))
  return invoke<T>(cmd, args)
}

export interface FileFilter {
  name: string
  extensions: string[]
}

export const api = {
  // ─────────────── 配置与实时数据 ───────────────

  getSettings: () => call<Settings>('get_settings'),
  saveSettings: (settings: Settings) => call<Settings>('save_settings', { settings }),
  resetSettings: () => call<Settings>('reset_settings'),
  /** 界面实际用的语言（`zh-CN` / `en-US`，"跟随系统"已经由后端换算好） */
  uiLanguage: () => call<string>('ui_language'),
  /** 语言变了之后收到新的语言；不读配置的窗口（气泡、庆祝动画）靠它换语言 */
  onUiLanguage: (handler: (lang: string) => void) =>
    onEvent<string>('ui-language', handler),
  getSnapshot: () => call<Snapshot>('get_snapshot'),
  salarySummary: () => call<SalarySummary>('salary_summary'),

  /** 每秒推送的实时数据 */
  async onTick(handler: (snap: Snapshot) => void): Promise<Unsubscribe> {
    if (!isTauri) return (await loadMock()).mockOnTick(handler)
    return listen<Snapshot>('tick', (e) => handler(e.payload))
  },

  /** 配置被任何一方修改（设置页、托盘菜单、热键）后收到全量配置 */
  async onSettingsChanged(handler: (settings: Settings) => void): Promise<Unsubscribe> {
    if (!isTauri) return (await loadMock()).mockOnSettings(handler)
    return listen<Settings>('settings-changed', (e) => handler(e.payload))
  },

  /** 主面板被要求跳转到某个页面（托盘菜单"设置…"等） */
  async onNavigate(handler: (page: string) => void): Promise<Unsubscribe> {
    if (!isTauri) return () => {}
    return listen<string>('navigate', (e) => handler(e.payload))
  },

  /**
   * 全局光标位置（相对桌宠窗口左上角的逻辑像素，60Hz 推送）。
   *
   * 桌宠是独立窗口，收不到窗口外的鼠标事件，眼睛要跨屏幕跟着转就得靠这个。
   * 按标签定向订阅：后端只推给桌宠窗口，不去打扰别的窗口。
   */
  async onPetCursor(handler: (pos: PetCursor) => void): Promise<Unsubscribe> {
    if (!isTauri) return () => {}
    return listen<PetCursor>(
      'pet-cursor',
      (e) => handler(e.payload),
      { target: currentWindowLabel() ?? undefined },
    )
  },

  // ─────────────── 窗口 ───────────────

  /**
   * 悬浮窗被显示 / 隐藏后收到。窗口的 hide() 不会改变页面的 visibilityState，
   * 页面要靠这个事件才知道自己看不见了，可以把费电的东西（视频背景）停掉。
   */
  onFloatVisibility: (handler: (visible: boolean) => void) =>
    onEvent<boolean>('float-visibility', handler),

  /** 主面板被叫出来 / 收进托盘后收到：收起来时页面里的定时刷新可以停掉 */
  onPanelVisibility: (handler: (visible: boolean) => void) =>
    onEvent<boolean>('panel-visibility', handler),

  setForm: (form: Form) => call<void>('set_form', { form }),
  /** 悬浮窗量好自己的内容尺寸后上报，让窗口贴合内容 */
  resizeFloat: (width: number, height: number) =>
    call<void>('resize_float', { width, height }),
  /** 用户开始亲手拖动悬浮窗：之后的位置变化才需要贴边吸附和记忆 */
  beginDrag: () => call<void>('begin_float_drag'),
  /** 用户开始亲手拖动桌宠：停下之后记住位置 */
  beginPetDrag: () => call<boolean>('begin_pet_drag'),
  openPetMenu: (x: number, y: number) => call<void>('open_pet_menu', { x, y }),
  toggleFloatVisible: () => call<boolean>('toggle_float_visible'),
  setFlexVisible: (visible: boolean) => call<void>('set_flex_visible', { visible }),
  /** 在鼠标位置弹出悬浮窗的右键菜单（独立小窗口） */
  openFloatMenu: (x: number, y: number) => call<void>('open_float_menu', { x, y }),
  /** 菜单窗口量好内容后收缩；坐标是相对窗口左上角的逻辑像素 */
  resizeMenu: (width: number, height: number) =>
    call<void>('resize_menu', { width, height }),
  closeMenu: () => call<void>('close_float_menu'),
  /** 仅浏览器预览用：模拟"右键弹出菜单" */
  onMenuRequest: async (handler: (pos: { x: number; y: number }) => void): Promise<Unsubscribe> => {
    if (!isTauri) return (await loadMock()).mockOnMenu(handler)
    return () => {}
  },
  openPanel: (page?: string) => call<void>('open_panel', { page }),
  /** 把主面板收进托盘（等同于点关闭按钮） */
  hidePanel: () => call<void>('hide_panel'),
  /** 发起调用的窗口此刻显示着没有。页面自己看不出来（窗口 hide() 之后 visibilityState 不变），
   *  所以启动时要问一次，之后靠 float-visibility / panel-visibility 事件跟着变 */
  windowVisible: () => call<boolean>('window_visible'),
  setHideMode: (mode: HideMode) => call<void>('set_hide_mode', { mode }),
  toggleClickThrough: () => call<boolean>('toggle_click_through'),
  setManualMode: (mode: ManualMode) => call<void>('set_manual_mode', { mode }),

  // ─────────────── 气泡与庆祝 ───────────────

  /** 告诉后端气泡窗口已就绪；返回是否还有待显示的气泡 */
  toastReady: () => call<boolean>('toast_ready'),
  nextToast: () => call<boolean>('next_toast'),
  closeToast: () => call<void>('close_toast'),
  celebrateReady: () => call<void>('celebrate_ready'),
  celebrateDone: () => call<void>('celebrate_done'),
  onToast: (handler: (msg: ToastMsg) => void) => onEvent<ToastMsg>('toast', handler),
  onCelebrate: (handler: (kind: string) => void) => onEvent<string>('celebrate', handler),

  // ─────────────── 历史与摸鱼 ───────────────

  getDaily: (from: string, to: string) => call<DayRecord[]>('get_daily', { from, to }),
  fetchHolidays: (year: number) => call<Record<string, DayOverride>>('fetch_holidays', { year }),
  getAppUsage: (date: string) => call<AppUsage[]>('get_app_usage', { date }),
  getAppUsageRange: (from: string, to: string) =>
    call<AppUsage[]>('get_app_usage_range', { from, to }),
  /** 某一天带薪摸鱼了多久、换来多少钱（今天的数据以实时快照为准） */
  paidFish: (date: string) => call<PaidFish>('paid_fish', { date }),
  /** 取走待弹的周报 / 月报；同一期只会返回一次 */
  takePeriodBriefs: () => call<PeriodBriefs>('take_period_briefs'),
  takeYesterdayBrief: () => call<DayRecord | null>('take_yesterday_brief'),

  // ─────────────── 文件与系统 ───────────────

  writeTextFile: (path: string, content: string) =>
    call<void>('write_text_file', { path, content }),
  writeBinaryFile: (path: string, bytes: number[]) =>
    call<void>('write_binary_file', { path, bytes }),
  openExternal: (target: string) => call<void>('open_external', { target }),
  pickBackground: (source: string) => call<string>('pick_background', { source }),
  clearBackground: () => call<void>('clear_background'),
  exportBackup: (path: string, password: string) =>
    call<number>('export_backup', { path, password }),
  importBackup: (path: string, password: string) =>
    call<ImportSummary>('import_backup', { path, password }),
  appInfo: () => call<AppInfo>('app_info'),
  checkUpdateNow: () => call<ReleaseInfo>('check_update_now'),
  /** 下载并安装新版本，返回是否即将重启 */
  installUpdateNow: () => call<boolean>('install_update_now'),
  onUpdateProgress: (handler: (progress: UpdateProgress) => void) =>
    onEvent<UpdateProgress>('update-progress', handler),
  syncTimeNow: () => call<SyncResult>('sync_time_now'),
  readLogTail: () => call<string>('read_log_tail'),
  openLogDir: () => call<void>('open_log_dir'),
  quit: () => call<void>('quit_app'),

  /** 调试用：把一段文字写进应用日志 */
  debugLog: (message: string) => call<void>('debug_log', { message }),

  /** 把本地文件路径转成页面里可用的地址（走资源协议） */
  fileUrl: (path: string) => (isTauri && path ? convertFileSrc(path) : ''),
  /** 弹出"另存为"对话框；用户取消时返回 null */
  async pickSavePath(filters: FileFilter[], defaultName: string): Promise<string | null> {
    if (!isTauri) return defaultName
    return save({ filters, defaultPath: defaultName })
  },

  /** 弹出"打开文件"对话框；用户取消时返回 null */
  async pickOpenPath(filters: FileFilter[]): Promise<string | null> {
    if (!isTauri) return null
    return open({ filters, multiple: false })
  },
}

async function onEvent<T>(event: string, handler: (payload: T) => void): Promise<Unsubscribe> {
  if (!isTauri) return () => {}
  return listen<T>(event, (e) => handler(e.payload))
}

/** 当前窗口的标签（float / panel / flex / toast / celebrate） */
export function currentWindowLabel(): string | null {
  if (!isTauri) return null
  try {
    return getCurrentWindow().label
  } catch {
    return null
  }
}
