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
import { ApiError, deleteFile, loadFleet, OFFLINE, saveActions, uploadFiles } from '@/data/api'
import { createSync } from '@/data/sync'
import { useToday } from '@/hooks/use-today'
import { buildUnits, type FleetUnit } from '@/lib/fleet'
import { emptyFleet, fleetReducer, needsReload, type FleetAction } from '@/store/fleet-reducer'
import type { FleetData, ISODate } from '@/types/fleet'

interface FleetStore {
  status: 'loading' | 'ready' | 'error'
  today: ISODate
  data: FleetData
  units: FleetUnit[]
  /** Sube cada vez que el servidor guarda algo. */
  saved: number
  /** Muestra el cambio de una vez y lo guarda en el servidor. */
  dispatch: Dispatch<FleetAction>
  /** Sube archivos a un registro, también a uno que se acaba de guardar. */
  attach: (entryId: string, files: File[]) => void
  detach: (attachmentId: string) => void
  /** Vuelve a pedir los datos tras guardar algo que no pasa por `dispatch`. */
  refresh: () => void
  reload: () => void
}

const FleetContext = createContext<FleetStore | null>(null)

export function FleetProvider({ children }: { children: ReactNode }) {
  const today = useToday()
  const [data, show] = useReducer(fleetReducer, emptyFleet)
  const [status, setStatus] = useState<FleetStore['status']>('loading')
  const [saved, setSaved] = useState(0)
  const [sync] = useState(() =>
    createSync<FleetAction>({
      save: async (actions) => {
        await saveActions(actions)
        setSaved((n) => n + 1)
        return !OFFLINE && needsReload(actions)
      },
      // Un fallo inmediato llega antes que el aviso de «registrado», que hay que quitar.
      onError: (error) => setTimeout(() => reportUnsaved(error), 100),
      onStale: (failed) => {
        const version = sync.version()
        loadFleet().then(
          (saved) => {
            // Si entretanto hubo otro cambio, lo recargado lo borraría de la pantalla.
            if (sync.version() === version) show({ type: 'loaded', data: saved })
            else sync.refresh()
          },
          // Si todo se guardó, lo que se ve sirve aunque falte lo calculado.
          () => failed && setStatus('error'),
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
      saved,
      dispatch: (action) => {
        show(action)
        sync.push(action)
      },
      attach: (entryId, files) => {
        if (!OFFLINE && files.length > 0) {
          sync.run(async () => {
            await uploadFiles(entryId, files)
            setSaved((n) => n + 1)
          })
        }
      },
      detach: (id) => {
        if (!OFFLINE) {
          sync.run(async () => {
            await deleteFile(id)
            setSaved((n) => n + 1)
          })
        }
      },
      refresh: () => {
        setSaved((n) => n + 1)
        sync.refresh()
      },
      // Se recarga la página entera porque la cuenta también pudo faltar.
      reload: () => window.location.reload(),
    }),
    [status, today, data, units, saved, sync],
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
