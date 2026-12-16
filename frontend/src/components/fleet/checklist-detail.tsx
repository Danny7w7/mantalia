import { Pencil } from 'lucide-react'
import { DetailList, SectionTitle } from '@/components/drawer/detail-list'
import { LoadError } from '@/components/fleet/load-error'
import { StatusPill } from '@/components/fleet/status-pill'
import { FilesField } from '@/components/forms/files-field'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { useServerData } from '@/hooks/use-server-data'
import { account } from '@/lib/account'
import { formatDate } from '@/lib/dates'
import { formatDistance } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { ChecklistPage } from '@/types/server'

/** Lo que se respondió en una inspección. */
export function ChecklistDetail({ checklistId }: { checklistId: string }) {
  const { data: fleet, attach } = useFleet()
  const { openModal } = useUi()
  const { data, error, retry } = useServerData<ChecklistPage>(`checklists/${checklistId}`)
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="m-5 h-80" />

  const { checklist, questions, changed } = data
  const vehicle = fleet.vehicles.find((v) => v.id === checklist.vehicleId)
  const details: [string, string][] = [
    ['Formulario', data.title],
    ['Vehículo', data.vehicle],
    ['Fecha', [formatDate(checklist.doneOn), checklist.time].filter(Boolean).join(' · ')],
  ]
  if (checklist.odometer !== null) {
    details.push([
      'Odómetro',
      formatDistance(checklist.odometer, vehicle?.distanceUnit ?? account.distanceUnit),
    ])
  }
  if (data.driver) details.push(['Conductor', data.driver])
  if (checklist.note) details.push(['Notas', checklist.note])

  return (
    <>
      <div className="space-y-5 p-5">
        <DetailList items={details} />
        <div>
          <SectionTitle>Respuestas</SectionTitle>
          <ul className="mt-1 divide-y divide-line rounded-xl border border-line">
            {questions.map((question) => (
              <li key={question.id} className="px-4 py-3">
                <p className="text-xs text-ink-secondary">{question.label}</p>
                <div className="mt-0.5 flex items-start justify-between gap-3">
                  <p className="min-w-0 whitespace-pre-wrap break-words text-sm text-ink">
                    {checklist.answers[question.id]?.join(', ') || '—'}
                  </p>
                  {changed.includes(question.id) && <StatusPill tone="warning">Cambió</StatusPill>}
                </div>
              </li>
            ))}
          </ul>
        </div>
        <FilesField entryIds={[checklistId]} onAdd={(files) => attach(checklistId, files)} />
      </div>
      {data.canEdit && (
        <div className="sticky bottom-0 flex border-t border-line bg-surface px-5 py-4">
          <Button
            variant="primary"
            className="h-11 flex-1 sm:h-10"
            onClick={() => openModal({ kind: 'checklist', checklistId })}
          >
            <Pencil /> Editar
          </Button>
        </div>
      )}
    </>
  )
}
