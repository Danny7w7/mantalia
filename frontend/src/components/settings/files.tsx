import { Paperclip, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { DataTable } from '@/components/fleet/data-table'
import { EmptyState } from '@/components/fleet/empty-state'
import { LoadError } from '@/components/fleet/load-error'
import { Meter } from '@/components/fleet/meter'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { Button } from '@/components/ui/button'
import { deleteFile } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { matchesQuery } from '@/lib/fleet'
import { plural } from '@/lib/format'
import { serverError } from '@/lib/server-error'
import { dateSortValue } from '@/lib/sort'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { FilesPage, StoredFile } from '@/types/server'

function usageTone(ratio: number) {
  if (ratio >= 0.95) return 'danger'
  return ratio >= 0.8 ? 'warning' : undefined
}

export function Files() {
  const { query } = useUi()
  const { data, error, retry } = useServerData<FilesPage>('files')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />

  const rows = data.files.filter((f) => matchesQuery(query, f.vehicle, f.name))
  const name = (file: StoredFile) => (
    <a
      href={`/attachments/${file.id}`}
      target="_blank"
      rel="noopener"
      className="break-all text-sm text-cyan underline-offset-4 hover:underline"
    >
      {file.name}
    </a>
  )

  return (
    <div className="space-y-5">
      <Panel title="Espacio" description={`${data.used} de ${data.quota} usados`}>
        <div className="space-y-4 px-5 pb-5">
          <Meter value={data.usedRatio} label="Espacio usado" tone={usageTone(data.usedRatio)} />
          {data.usage.length > 0 && (
            <dl className="flex flex-wrap gap-x-8 gap-y-3 tabular-nums">
              {data.usage.map((usage) => (
                <div key={usage.label}>
                  <dt className="text-xs text-ink-secondary">{usage.label}</dt>
                  <dd className="text-sm text-ink">
                    {usage.size} · {plural(usage.files, 'archivo', 'archivos')}
                  </dd>
                </div>
              ))}
            </dl>
          )}
        </div>
      </Panel>
      <Panel title="Archivos" description="Las fotos y documentos de los registros.">
        {data.files.length === 0 ? (
          <EmptyState
            icon={Paperclip}
            title="No hay archivos"
            description="Se agregan al registrar un gasto, un pago, un repostaje o un servicio."
            className="border-t border-line"
          />
        ) : rows.length === 0 ? (
          <NoResults description="Se busca por vehículo o por el nombre del archivo." />
        ) : (
          <DataTable
            rows={rows}
            rowKey={(f) => f.id}
            columns={[
              { header: 'Archivo', sort: (f) => f.name, cell: name },
              { header: 'Registro', sort: (f) => f.kind, cell: (f) => f.kind },
              { header: 'Vehículo', sort: (f) => f.vehicle, cell: (f) => f.vehicle },
              { header: 'Fecha', sort: (f) => dateSortValue(f.date), cell: (f) => f.date },
              { header: 'Tamaño', sort: (f) => f.sizeBytes, align: 'right', cell: (f) => f.size },
              { header: 'Acciones', align: 'right', cell: (f) => <DeleteFile file={f} /> },
            ]}
            card={(f) => (
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  {name(f)}
                  <p className="mt-1 text-xs text-ink-secondary">
                    {[f.kind, f.vehicle, f.date, f.size].filter(Boolean).join(' · ')}
                  </p>
                </div>
                <DeleteFile file={f} />
              </div>
            )}
          />
        )}
      </Panel>
    </div>
  )
}

/** Borra al segundo clic. */
function DeleteFile({ file }: { file: StoredFile }) {
  const { refresh } = useFleet()
  const [asking, setAsking] = useState(false)
  const [busy, setBusy] = useState(false)

  const remove = async () => {
    setBusy(true)
    try {
      await deleteFile(file.id)
      toast.success('Archivo eliminado', { description: file.name })
      refresh()
    } catch (error) {
      toast.error('No se eliminó', { description: serverError(error) })
      setBusy(false)
    }
  }

  if (!asking) {
    return (
      <Button
        size="sm"
        variant="ghost"
        aria-label={`Eliminar ${file.name}`}
        onClick={() => setAsking(true)}
      >
        <Trash2 />
      </Button>
    )
  }
  return (
    <span className="inline-flex shrink-0 gap-1">
      <Button size="sm" variant="ghost" disabled={busy} onClick={() => setAsking(false)}>
        No
      </Button>
      <Button
        size="sm"
        className="text-danger"
        autoFocus
        disabled={busy}
        onClick={() => void remove()}
      >
        Eliminar
      </Button>
    </span>
  )
}
