import { useState } from 'react'

/**
 * Conserva el último valor no nulo. Los paneles lo usan para no quedarse en
 * blanco mientras termina su animación de cierre.
 */
export function useLast<T>(value: T | null): T | null {
  const [last, setLast] = useState(value)
  if (value !== null && value !== last) setLast(value)
  return value ?? last
}
