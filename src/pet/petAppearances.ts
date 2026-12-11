import type { PetCharacter } from '../api/types'
import type { PetMood } from './petTypes'

import dafeiyuIdle from './assets/dafeiyu/notail_idle.webp?url'
import dafeiyuBlink from './assets/dafeiyu/notail_blink.webp?url'
import dafeiyuShy from './assets/dafeiyu/notail_shy.webp?url'
import dafeiyuHappy from './assets/dafeiyu/notail_happy2.webp?url'
import claudeIdle from './assets/claude/notail_idle.webp?url'
import claudeBlink from './assets/claude/notail_blink.webp?url'
import claudeShy from './assets/claude/notail_shy.webp?url'
import claudeHappy from './assets/claude/notail_happy2.webp?url'
import gptIdle from './assets/gpt/notail_idle.webp?url'
import gptBlink from './assets/gpt/notail_blink.webp?url'
import gptShy from './assets/gpt/notail_shy.webp?url'
import gptHappy from './assets/gpt/notail_happy2.webp?url'
import geminiIdle from './assets/gemini/notail_idle.webp?url'
import geminiBlink from './assets/gemini/notail_blink.webp?url'
import geminiShy from './assets/gemini/notail_shy.webp?url'
import geminiHappy from './assets/gemini/notail_happy2.webp?url'

type Point = readonly [x: number, y: number]

export interface IrisPalette {
  rim: string
  gradient: readonly [string, string, string, string, string]
  glow: string
  pupil: string
  core: string
  shadow: string
}

export interface PetEye {
  center: Point
  radius: Point
  outline: readonly Point[]
  iris: IrisPalette
}

export interface PetFace {
  cx: number
  cy: number
  rx: number
  ry: number
}

interface PetArms {
  shoulders: readonly [Point, Point]
  scale: number
  sleeve: readonly [string, string, string]
  outline: string
  cuff: string
  cuffOutline: string
  trim: string
  button: string
}

interface SpriteSet {
  sprites: Record<PetMood, string>
  headMaxY: number
  eyes: readonly [PetEye, PetEye]
  cheeks: readonly [Point, Point]
  face: PetFace
  arms: PetArms
}

const ocean: IrisPalette = {
  rim: '#1a2446',
  gradient: ['#162654', '#28407c', '#5898ca', '#b6e4f6', '#90b8cc'],
  glow: 'rgba(164, 226, 248, 0.62)',
  pupil: 'rgba(10, 30, 74, 0.92)',
  core: 'rgba(4, 18, 52, 0.96)',
  shadow: 'rgba(18, 28, 64, 0.40)',
}

const amber: IrisPalette = {
  rim: '#694029',
  gradient: ['#492724', '#8c4d32', '#d88b42', '#ffce75', '#efaa57'],
  glow: 'rgba(255, 213, 136, 0.62)',
  pupil: 'rgba(86, 38, 28, 0.88)',
  core: 'rgba(54, 23, 21, 0.92)',
  shadow: 'rgba(74, 32, 32, 0.38)',
}

const lavender: IrisPalette = {
  rim: '#534575',
  gradient: ['#40355f', '#64538f', '#9a87cf', '#d7c8f5', '#b6a4e7'],
  glow: 'rgba(214, 194, 255, 0.6)',
  pupil: 'rgba(69, 48, 109, 0.78)',
  core: 'rgba(53, 37, 83, 0.90)',
  shadow: 'rgba(53, 37, 83, 0.36)',
}

const rose: IrisPalette = {
  rim: '#623954',
  gradient: ['#462740', '#7e3d69', '#c36ba1', '#ffb2cd', '#e88eb5'],
  glow: 'rgba(255, 175, 220, 0.58)',
  pupil: 'rgba(86, 38, 79, 0.88)',
  core: 'rgba(56, 29, 60, 0.94)',
  shadow: 'rgba(62, 32, 61, 0.38)',
}

/** 坐标均以 224 × 278 的待机图为基准。新素材的眼眶取睫毛与刘海内缘。 */
export const PET_APPEARANCES: Record<PetCharacter, SpriteSet> = {
  dafeiyu: {
    sprites: { idle: dafeiyuIdle, blink: dafeiyuBlink, shy: dafeiyuShy, happy: dafeiyuHappy },
    headMaxY: 150,
    cheeks: [[0.372 * 224, 0.562 * 278], [0.616 * 224, 0.562 * 278]],
    face: { cx: 109, cy: 140, rx: 37, ry: 32 },
    arms: {
      shoulders: [[0.39 * 224, 0.653 * 278], [0.61 * 224, 0.653 * 278]],
      scale: 1,
      sleeve: ['#1f223b', '#272b4b', '#31365e'],
      outline: '#181a2e', cuff: '#f8f9fe', cuffOutline: '#252844',
      trim: 'rgba(205, 212, 232, 0.85)', button: '#e7c67b',
    },
    eyes: [
      {
        center: [84.5, 137.4], radius: [9.7, 10.2], iris: ocean,
        outline: [[69.8, 132.8], [76, 128], [85, 127.4], [93.5, 129.4], [97.2, 134.5],
          [95.5, 143.5], [89, 147.2], [80, 147.2], [72.5, 143.8], [69.8, 138]],
      },
      {
        center: [133.5, 137.2], radius: [9.8, 10.2], iris: ocean,
        outline: [[120.8, 134.5], [124.5, 129.2], [133.5, 127.2], [142.5, 128], [148.2, 132.8],
          [148.2, 138], [145.5, 143.8], [138, 147.2], [129, 147.2], [122.5, 143.5]],
      },
    ],
  },
  claude: {
    sprites: { idle: claudeIdle, blink: claudeBlink, shy: claudeShy, happy: claudeHappy },
    headMaxY: 158,
    cheeks: [[78, 146], [146, 145]],
    face: { cx: 111, cy: 133, rx: 43, ry: 26 },
    arms: {
      shoulders: [[92, 168], [131, 168]],
      scale: 0.86,
      sleeve: ['#352621', '#46322b', '#684538'],
      outline: '#2c1c18', cuff: '#fff0dd', cuffOutline: '#684638',
      trim: '#ebcc9d', button: '#e4a457',
    },
    eyes: [
      {
        center: [89, 130.5], radius: [8.8, 10], iris: amber,
        outline: [[74, 130], [78, 124], [84, 121], [92.5, 122], [97, 128], [98, 136],
          [94, 140], [87, 141], [79, 139], [75, 135]],
      },
      {
        center: [133, 128.5], radius: [9.1, 10], iris: amber,
        outline: [[121, 128.5], [124, 123], [130, 119.5], [138, 120], [145, 124], [147, 129],
          [145, 134], [140, 138], [132, 139.5], [125, 136]],
      },
    ],
  },
  gpt: {
    sprites: { idle: gptIdle, blink: gptBlink, shy: gptShy, happy: gptHappy },
    headMaxY: 169,
    cheeks: [[85, 154], [148, 154]],
    face: { cx: 116, cy: 143, rx: 42, ry: 26 },
    arms: {
      shoulders: [[101, 179], [134, 179]],
      scale: 0.89,
      sleeve: ['#c2b4d9', '#ded4eb', '#f1ecf9'],
      outline: '#6a5a82', cuff: '#fcf6ff', cuffOutline: '#7b6899',
      trim: '#f7efff', button: '#9679b3',
    },
    eyes: [
      {
        center: [96, 143], radius: [9.7, 9.9], iris: lavender,
        outline: [[79.5, 139], [84, 135], [91, 133], [99, 134], [103.5, 137.5], [105, 144],
          [103, 150], [96, 153], [89, 152], [83, 147.5]],
      },
      {
        center: [139, 142], radius: [9.4, 10], iris: lavender,
        outline: [[128.5, 142], [131, 136], [137, 132.5], [144, 132.5], [150, 135],
          [152, 140], [151, 145], [147, 150], [140, 153], [133, 151], [129, 147]],
      },
    ],
  },
  gemini: {
    sprites: { idle: geminiIdle, blink: geminiBlink, shy: geminiShy, happy: geminiHappy },
    headMaxY: 161,
    cheeks: [[79, 149], [146, 149]],
    face: { cx: 113, cy: 137, rx: 43, ry: 25 },
    arms: {
      shoulders: [[92, 171], [133, 171]],
      scale: 0.90,
      sleeve: ['#272044', '#383060', '#52477d'],
      outline: '#241c3c', cuff: '#f2e8fd', cuffOutline: '#493762',
      trim: '#e6c787', button: '#ac93e7',
    },
    eyes: [
      {
        center: [92, 134.5], radius: [9.3, 10.1], iris: rose,
        outline: [[76.5, 131], [80.5, 126], [87, 124], [95, 125], [100, 129], [102, 135],
          [99.5, 141], [94.5, 144], [87, 144], [80, 140]],
      },
      {
        center: [137, 134.5], radius: [9.2, 10.3], iris: amber,
        outline: [[127, 134], [129, 128], [135, 124.5], [142, 124], [148, 127], [152, 132],
          [151, 137], [148, 142], [141, 145], [134, 144], [129, 140]],
      },
    ],
  },
}
