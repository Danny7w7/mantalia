import { expect, it } from 'vitest'
import { dateTicks, dayNumber } from '@/lib/date-ticks'

const range = (from: string, to: string) => dateTicks(dayNumber(from), dayNumber(to))

it('marca los meses en un rango largo y los días en uno corto', () => {
  const year = range('2025-01-15', '2025-12-20')
  expect(year.monthly).toBe(true)
  expect(year.days[0]).toBe(dayNumber('2025-02-01'))
  expect(year.days.length).toBeLessThanOrEqual(8)
  const week = range('2025-03-01', '2025-03-06')
  expect(week.monthly).toBe(false)
  expect(week.days).toHaveLength(6)
  expect(range('2025-03-01', '2025-03-01').days).toHaveLength(1)
})
