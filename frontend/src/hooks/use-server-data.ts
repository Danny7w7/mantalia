import { useEffect, useState } from 'react'
import { ApiError, loadJson } from '@/data/api'
import { useFleet } from '@/store/fleet-store'

interface ServerData<T> {
  /** Mientras llega lo nuevo, sigue lo anterior. */
  data: T | null
  loading: boolean
  error: string | null
  retry: () => void
}

/** Pide `path` y lo vuelve a pedir cuando cambia o cuando se guarda algo en el panel. */
export function useServerData<T>(path: string): ServerData<T> {
  const { saved } = useFleet()
  const [attempt, setAttempt] = useState(0)
  const request = `${path}#${saved}#${attempt}`
  const [result, setResult] = useState<{
    request: string
    data: T | null
    error: string | null
  }>({ request: '', data: null, error: null })

  useEffect(() => {
    let current = true
    loadJson<T>(path).then(
      (data) => current && setResult({ request, data, error: null }),
      (error: unknown) => {
        if (!current) return
        if (error instanceof ApiError && error.goto) window.location.assign(error.goto)
        else {
          const message = error instanceof Error ? error.message : 'No se pudo cargar.'
          setResult({ request, data: null, error: message })
        }
      },
    )
    return () => {
      current = false
    }
  }, [path, request])

  return {
    data: result.data,
    loading: result.request !== request,
    error: result.error,
    retry: () => setAttempt((n) => n + 1),
  }
}
