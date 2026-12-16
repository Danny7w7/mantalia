import { Pencil } from 'lucide-react'
import { useState } from 'react'
import { toast } from 'sonner'
import { DetailList, SectionTitle } from '@/components/drawer/detail-list'
import { Insight } from '@/components/fleet/insight'
import { LoadError } from '@/components/fleet/load-error'
import { StatusPill } from '@/components/fleet/status-pill'
import { DeleteButton } from '@/components/forms/delete-button'
import { FilesField } from '@/components/forms/files-field'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { deleteEntry } from '@/data/api'
import { linkedModal } from '@/hooks/use-linked-modal'
import { useServerData } from '@/hooks/use-server-data'
import { serverError } from '@/lib/server-error'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { EntryView } from '@/types/server'

/** Cualquier registro, tal como lo guarda el servidor. */
export function EntryDetail({ entryId, onDone }: { entryId: string; onDone: () => void }) {
  const { data: fleet, attach, refresh } = useFleet()
  const { openModal } = useUi()
  const { data, error, retry } = useServerData<EntryView>(`entries/${entryId}`)
  const [failure, setFailure] = useState('')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="m-5 h-80" />

  const form =
    data.canEdit && !data.locked
      ? linkedModal(new URLSearchParams({ edit: data.kind, id: entryId }), fleet)
      : null
  const remove = async () => {
    try {
      await deleteEntry(entryId)
    } catch (reason) {
      setFailure(serverError(reason))
      return
    }
    // Primero se cierra, para no volver a pedir el que ya no está.
    onDone()
    refresh()
    toast.success('Registro eliminado')
  }

  return (
    <>
      <div className="space-y-5 p-5">
        <div>
          <div className="flex items-start justify-between gap-4">
            <p className="min-w-0 text-base font-semibold text-ink">{data.title}</p>
            {data.amount && (
              <p
                className={cn(
                  'shrink-0 font-mono text-base font-semibold tabular-nums',
                  data.amountClass === 'pos' ? 'text-active' : 'text-ink',
                )}
              >
                {data.amount}
              </p>
            )}
          </div>
          {data.insight && <Insight insight={data.insight} />}
        </div>
        {data.sections.map((section) => (
          <div key={section.title}>
            {section.title && <SectionTitle>{section.title}</SectionTitle>}
            <DetailList items={section.rows.map((row) => [row.label, row.value])} />
          </div>
        ))}
        {data.answers.length > 0 && (
          <div>
            <SectionTitle>Respuestas</SectionTitle>
            <ul className="divide-y divide-line rounded-xl border border-line">
              {data.answers.map((answer, i) => (
                <li key={i} className="px-4 py-3">
                  <p className="text-xs text-ink-secondary">{answer.question}</p>
                  <div className="mt-0.5 flex items-start justify-between gap-3">
                    <p className="min-w-0 whitespace-pre-wrap break-words text-sm text-ink">
                      {answer.answer}
                    </p>
                    {answer.changed && <StatusPill tone="warning">Cambió</StatusPill>}
                  </div>
                </li>
              ))}
            </ul>
          </div>
        )}
        {data.note && <p className="whitespace-pre-wrap text-sm text-ink">{data.note}</p>}
        <FilesField
          entryIds={[entryId]}
          stored={data.files}
          canAdd={data.canAttach}
          canRemove={data.canEdit}
          onAdd={(files) => attach(entryId, files)}
        />
        {data.canEdit && data.locked && <p className="text-xs text-ink-secondary">{data.locked}</p>}
        {data.canDelete && <DeleteButton what="registro" onDelete={() => void remove()} />}
        {failure && (
          <p role="alert" className="text-xs text-danger">
            {failure}
          </p>
        )}
      </div>
      {form && (
        <div className="sticky bottom-0 flex border-t border-line bg-surface px-5 py-4">
          <Button variant="primary" className="h-11 flex-1 sm:h-10" onClick={() => openModal(form)}>
            <Pencil /> Editar
          </Button>
        </div>
      )}
    </>
  )
}
