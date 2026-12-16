// "抽一签"的签文：中英文各一份，按界面语言取。
import { currentLocale } from '../i18n'

import en from './fortunes.en-US.json'
import zh from './fortunes.json'

export interface Fortune {
  level: string
  title: string
  text: string
}

/** 某种语言下的全部签文 */
export function fortunesFor(locale: string): Fortune[] {
  return locale === 'en-US' ? en : zh
}

/** 当前界面语言下的全部签文 */
export function currentFortunes(): Fortune[] {
  return fortunesFor(currentLocale())
}
