const DRAG_DISTANCE = 6
const HOLD_MS = 320

export interface PetPointer {
  pointerId: number
  x: number
  y: number
}

export class PetMouseGesture {
  private pending: { point: PetPointer; startedAt: number; timer: ReturnType<typeof setTimeout> } | null = null

  constructor(private readonly onDrag: (point: PetPointer) => void) {}

  press(point: PetPointer): boolean {
    if (this.pending) return false
    const timer = setTimeout(() => this.startDrag(point), HOLD_MS)
    this.pending = { point, startedAt: performance.now(), timer }
    return true
  }

  move(point: PetPointer): void {
    const start = this.pending?.point
    if (start?.pointerId === point.pointerId && this.distance(start, point) >= DRAG_DISTANCE) {
      this.startDrag(start)
    }
  }

  release(point: PetPointer): PetPointer | null {
    const pending = this.pending
    if (!pending || !this.cancel(point.pointerId)) return null
    if (performance.now() - pending.startedAt > HOLD_MS) return null
    return this.distance(pending.point, point) < DRAG_DISTANCE ? pending.point : null
  }

  cancel(pointerId = this.pending?.point.pointerId): boolean {
    if (!this.pending || this.pending.point.pointerId !== pointerId) return false
    clearTimeout(this.pending.timer)
    this.pending = null
    return true
  }

  private startDrag(point: PetPointer): void {
    if (this.cancel(point.pointerId)) this.onDrag(point)
  }

  private distance(start: PetPointer, point: PetPointer): number {
    return Math.hypot(point.x - start.x, point.y - start.y)
  }
}
