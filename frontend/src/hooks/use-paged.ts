import { useState } from 'react'

/** Muestra una lista larga por partes. Si cambia `key`, vuelve a la primera. */
export function usePaged<T>(items: T[], size = 25, key = '') {
  const [page, setPage] = useState({ key, limit: size })
  const limit = page.key === key ? page.limit : size
  return {
    visible: items.slice(0, limit),
    hasMore: items.length > limit,
    showMore: () => setPage({ key, limit: limit + size }),
  }
}
