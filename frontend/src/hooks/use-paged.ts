import { useState } from 'react'

/** Muestra una lista larga por partes. */
export function usePaged<T>(items: T[], size = 25) {
  const [limit, setLimit] = useState(size)
  return {
    visible: items.slice(0, limit),
    hasMore: items.length > limit,
    showMore: () => setLimit(limit + size),
  }
}
