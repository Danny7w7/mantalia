/** Cola de cambios por guardar. La pantalla no espera: ya los muestra. */
export interface Sync<T> {
  push: (action: T) => void
  /**
   * Algo que va después de lo que está en la cola, como subir la foto de un gasto
   * recién registrado. Si lo anterior no se guardó, no se hace.
   */
  run: (task: () => Promise<void>) => void
  /** Si no queda nada por guardar. */
  idle: () => boolean
  /** Cuántos cambios van: si aumenta durante una recarga, lo recargado ya es viejo. */
  version: () => number
  /** Pide una recarga, ahora o cuando la cola termine. */
  refresh: () => void
}

interface SyncOptions<T> {
  /** Devuelve `true` si después de guardar hay que volver a pedir los datos. */
  save: (actions: T[]) => Promise<boolean | void>
  onError: (error: unknown) => void
  /**
   * La cola terminó y lo que se ve puede no ser lo guardado: porque algo falló o
   * porque falta lo que calcula el servidor.
   */
  onStale: (failed: boolean) => void
}

/**
 * Guarda los cambios en orden. Los que se hacen en el mismo instante, como un
 * conductor nuevo y su contrato, van en un solo envío para que no queden a medias.
 */
export function createSync<T>({ save, onError, onStale }: SyncOptions<T>): Sync<T> {
  let batch: T[] = []
  let pending = 0
  let version = 0
  let stale = false
  let failed = false
  let last = Promise.resolve()

  const enqueue = (task: () => Promise<boolean | void>) => {
    pending++
    version++
    last = last.then(async () => {
      try {
        if (await task()) stale = true
      } catch (error) {
        failed = true
        onError(error)
      }
      pending--
      if (pending > 0 || !(stale || failed)) return
      const broken = failed
      stale = false
      failed = false
      onStale(broken)
    })
  }

  return {
    idle: () => pending === 0,
    version: () => version,
    push(action) {
      batch.push(action)
      if (batch.length > 1) return
      enqueue(() => {
        const actions = batch
        batch = []
        return save(actions)
      })
    },
    run: (task) =>
      enqueue(async () => {
        if (failed) return false
        await task()
        return true
      }),
    refresh() {
      if (pending > 0) stale = true
      else onStale(false)
    },
  }
}
