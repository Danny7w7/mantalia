import { ChevronRight, ClipboardCheck, Plus } from 'lucide-react'
import { EmptyState } from '@/components/fleet/empty-state'
import { LoadError } from '@/components/fleet/load-error'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { StatusPill } from '@/components/fleet/status-pill'
import { Button } from '@/components/ui/button'
import { Skeleton } from '@/components/ui/skeleton'
import { useServerData } from '@/hooks/use-server-data'
import { matchesQuery } from '@/lib/fleet'
import { plural } from '@/lib/format'
import { useUi } from '@/store/ui-store'
import type { ChecklistTemplatesPage } from '@/types/server'

/** Los formularios con los que se llenan los checklists. */
export function Checklists() {
  const { query, openModal } = useUi()
  const { data, error, retry } = useServerData<ChecklistTemplatesPage>('checklist-forms')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="h-96 rounded-xl" />

  const rows = data.forms.filter((form) => matchesQuery(query, undefined, form.title))
  return (
    <Panel
      title="Checklists"
      description="Qué se revisa en cada inspección. Se llenan desde Acción Rápida."
      actions={
        data.canCreate && (
          <Button onClick={() => openModal({ kind: 'checklist-form' })}>
            <Plus /> Agregar
          </Button>
        )
      }
    >
      {data.forms.length === 0 ? (
        <EmptyState
          icon={ClipboardCheck}
          title="Aún no hay formularios"
          description="Crea uno con las preguntas que se deben responder."
          className="border-t border-line"
        />
      ) : rows.length === 0 ? (
        <NoResults description="Se busca por título." />
      ) : (
        <ul>
          {rows.map((form) => (
            <li key={form.id} className="border-t border-line">
              <button
                type="button"
                onClick={() => openModal({ kind: 'checklist-form', formId: form.id })}
                className="flex w-full items-center gap-3 px-5 py-3 text-left transition-colors hover:bg-elevated"
              >
                <span className="min-w-0 flex-1">
                  <span className="block text-sm font-medium text-ink">{form.title}</span>
                  <span className="mt-0.5 block text-xs tabular-nums text-ink-secondary">
                    {plural(form.questions.length, 'pregunta', 'preguntas')} ·{' '}
                    {form.uses > 0 ? `usado ${plural(form.uses, 'vez', 'veces')}` : 'sin usar'}
                  </span>
                </span>
                {!form.active && <StatusPill tone="idle">Inactivo</StatusPill>}
                <ChevronRight className="size-4 shrink-0 text-ink-secondary" aria-hidden="true" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  )
}
