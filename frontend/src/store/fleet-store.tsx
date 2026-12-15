import {
  createContext,
  use,
  useEffect,
  useMemo,
  useReducer,
  useState,
  type Dispatch,
  type ReactNode,
} from 'react'
import { toast } from 'sonner'
import { ApiError, loadFleet, saveActions } from '@/data/api'
import { createSync } from '@/data/sync'
import { useToday } from '@/hooks/use-today'
import { buildUnits, type FleetUnit } from '@/lib/fleet'
import { emptyFleet, fleetReducer, type FleetAction } from '@/store/fleet-reducer'
import type { FleetData, ISODate } from '@/types/fleet'

interface FleetStore {
  status: 'loading' | 'ready' | 'error'
  today: ISODate
  data: FleetData
  units: FleetUnit[]
  /** Muestra el cambio de una vez y lo guarda en el servidor. */
  dispatch: Dispatch<FleetAction>
  reload: () => void
}

const FleetContext = createContext<FleetStore | null>(null)

export function FleetProvider({ children }: { children: ReactNode }) {
  const today = useToday()
  const [data, show] = useReducer(fleetReducer, emptyFleet)
  const [status, setStatus] = useState<FleetStore['status']>('loading')
  const [sync] = useState(() =>
    createSync<FleetAction>({
      save: saveActions,
      // Un fallo inmediato llega antes que el aviso de «registrado», que hay que quitar.
      onError: (error) => setTimeout(() => reportUnsaved(error), 100),
      onStale: () => {
        // Vuelve a lo que sí quedó guardado.
        loadFleet().then(
          // Si entretanto hubo otro cambio, recargar ahora lo borraría de la pantalla.
          (saved) => sync.idle() && show({ type: 'loaded', data: saved }),
          () => setStatus('error'),
        )
      },
    }),
  )

  useEffect(() => {
    let cancelled = false
    loadFleet().then(
      (loaded) => {
        if (cancelled) return
        show({ type: 'loaded', data: loaded })
        setStatus('ready')
      },
      (error: unknown) => {
        if (cancelled) return
        if (error instanceof ApiError && error.goto) window.location.replace(error.goto)
        else setStatus('error')
      },
    )
    return () => {
      cancelled = true
    }
  }, [])

  useEffect(() => {
    const warn = (event: BeforeUnloadEvent) => {
      if (!sync.idle()) event.preventDefault()
    }
    window.addEventListener('beforeunload', warn)
    return () => window.removeEventListener('beforeunload', warn)
  }, [sync])

  const units = useMemo(() => buildUnits(data, today), [data, today])
  const value = useMemo<FleetStore>(
    () => ({
      status,
      today,
      data,
      units,
      dispatch: (action) => {
        show(action)
        sync.push(action)
      },
      // Se recarga la página entera porque la cuenta también pudo faltar.
      reload: () => window.location.reload(),
    }),
    [status, today, data, units, sync],
  )

  return <FleetContext value={value}>{children}</FleetContext>
}

function reportUnsaved(error: unknown) {
  // El aviso de «registrado» ya no es cierto, ni tiene sentido deshacerlo.
  toast.dismiss()
  const goto = error instanceof ApiError ? error.goto : undefined
  toast.error('El último cambio no se guardó', {
    description: goto
      ? 'Tu sesión terminó. Entra otra vez y vuelve a registrarlo.'
      : error instanceof Error && error.message,
    duration: goto ? Infinity : 12_000,
    action: goto && { label: 'Entrar', onClick: () => window.location.assign(goto) },
  })
}

export function useFleet(): FleetStore {
  const store = use(FleetContext)
  if (!store) throw new Error('useFleet debe usarse dentro de <FleetProvider>')
  return store
}
