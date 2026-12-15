import { useEffect, useState } from 'react'
import { todayISO } from '@/lib/dates'

/** La fecha de hoy en la cuenta. Cambia sola si la app queda abierta a medianoche. */
export function useToday() {
  const [today, setToday] = useState(() => todayISO())
  useEffect(() => {
    const timer = setInterval(() => setToday(todayISO()), 60_000)
    return () => clearInterval(timer)
  }, [])
  return today
}
