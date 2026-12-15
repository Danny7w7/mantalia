/** Cola de cambios por guardar. La pantalla no espera: ya los muestra. */
export interface Sync<T> {
  push: (action: T) => void
  /** Si no queda nada por guardar. */
  idle: () => boolean
}

interface SyncOptions<T> {
  save: (actions: T[]) => Promise<void>
  onError: (error: unknown) => void
  /** Algo falló y la cola ya terminó: lo que se ve puede no ser lo guardado. */
  onStale: () => void
}

/**
 * Guarda los cambios en orden. Los que se hacen en el mismo instante, como un
 * conductor nuevo y su contrato, van en un solo envío para que no queden a medias.
 */
export function createSync<T>({ save, onError, onStale }: SyncOptions<T>): Sync<T> {
  let batch: T[] = []
  let pending = 0
  let stale = false
  let last = Promise.resolve()

  const settle = () => {
    pending--
    if (pending > 0 || !stale) return
    stale = false
    onStale()
  }

  return {
    idle: () => pending === 0,
    push(action) {
      batch.push(action)
      if (batch.length > 1) return
      pending++
      last = last.then(async () => {
        const actions = batch
        batch = []
        try {
          await save(actions)
        } catch (error) {
          stale = true
          onError(error)
        }
        settle()
      })
    },
  }
}
