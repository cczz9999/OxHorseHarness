const MIN_STROKE = 14
const STROKE_TIMEOUT_MS = 2200

interface Point { x: number; y: number }

/** 将 KuroCat 的笔画阈值应用于等比例换算后的场景坐标。 */
export class PetStrokes {
  private previous: Point | null = null
  private anchor: Point | null = null
  private direction: Point | null = null
  private travel = 0
  private reverseTravel = 0
  private reversals = 0
  private lastMove = 0

  move(x: number, y: number, now: number): number {
    if (now - this.lastMove > STROKE_TIMEOUT_MS) this.reset()
    const point = { x, y }
    const previous = this.previous
    this.previous = point
    if (!previous) {
      this.anchor = point
      this.lastMove = now
      return 0
    }

    const dx = x - previous.x
    const dy = y - previous.y
    const distance = Math.hypot(dx, dy)
    if (distance <= 1.5 || distance >= 80) return 0
    this.lastMove = now
    if (!this.direction) {
      const anchor = this.anchor ?? previous
      const fromAnchor = Math.hypot(x - anchor.x, y - anchor.y)
      if (fromAnchor >= MIN_STROKE) {
        this.direction = { x: (x - anchor.x) / fromAnchor, y: (y - anchor.y) / fromAnchor }
        this.travel = fromAnchor
      }
      return 0
    }

    const direction = { x: dx / distance, y: dy / distance }
    if (direction.x * this.direction.x + direction.y * this.direction.y >= 0.35) {
      this.travel += distance
      this.reverseTravel = Math.max(0, this.reverseTravel - distance * 0.5)
    } else {
      this.reverseTravel += distance
      if (this.travel >= MIN_STROKE && this.reverseTravel >= MIN_STROKE) {
        this.reversals += 1
        this.direction = direction
        this.travel = this.reverseTravel
        this.reverseTravel = 0
      }
    }
    return this.reversals >= 2 ? distance * 0.015 : 0
  }

  reset(): void {
    if (!this.previous) return
    this.previous = this.anchor = this.direction = null
    this.travel = this.reverseTravel = this.reversals = 0
  }
}
