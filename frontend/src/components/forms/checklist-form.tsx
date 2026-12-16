import { ClipboardCheck } from 'lucide-react'
import { useRef, useState, type FormEvent } from 'react'
import { useNavigate } from 'react-router'
import { toast } from 'sonner'
import { EmptyState } from '@/components/fleet/empty-state'
import { LoadError } from '@/components/fleet/load-error'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FilesField } from '@/components/forms/files-field'
import { FormFooter } from '@/components/forms/form-footer'
import { OdometerInput } from '@/components/forms/odometer-input'
import { QuestionField } from '@/components/forms/question-field'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { deleteChecklist, saveChecklist } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { account } from '@/lib/account'
import { isAnswered, missingAnswers } from '@/lib/checklist'
import { currentTime, isValidISODate } from '@/lib/dates'
import { newId } from '@/lib/id'
import { odometerError, odometerWarning } from '@/lib/odometer'
import { serverError } from '@/lib/server-error'
import { useFleet } from '@/store/fleet-store'
import type { Answers, ChecklistPage, ChecklistTemplate } from '@/types/server'

/** `Select` no admite una opción vacía. */
const NOBODY = 'nobody'

interface ChecklistFormProps {
  vehicleId?: string
  /** Sin él, se llena uno nuevo. */
  checklistId?: string
  onDone: () => void
}

export function ChecklistForm({ vehicleId, checklistId, onDone }: ChecklistFormProps) {
  return checklistId ? (
    <Existing checklistId={checklistId} onDone={onDone} />
  ) : (
    <New vehicleId={vehicleId} onDone={onDone} />
  )
}

function Existing({ checklistId, onDone }: { checklistId: string; onDone: () => void }) {
  const { data, error, retry } = useServerData<ChecklistPage>(`checklists/${checklistId}`)
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="m-5 h-80" />
  return <Fill saved={data} templates={[]} onDone={onDone} />
}

function New({ vehicleId, onDone }: { vehicleId?: string; onDone: () => void }) {
  const navigate = useNavigate()
  const { data, error, retry } = useServerData<ChecklistTemplate[]>('checklists/new')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="m-5 h-80" />
  if (data.length > 0) return <Fill vehicleId={vehicleId} templates={data} onDone={onDone} />
  return (
    <EmptyState
      icon={ClipboardCheck}
      title="No hay formularios para llenar"
      description="Primero se define qué se revisa en cada inspección."
      action={
        account.canSeeChecklists && (
          <Button
            onClick={() => {
              onDone()
              void navigate('/configuracion/checklists')
            }}
          >
            Ver formularios
          </Button>
        )
      }
    />
  )
}

interface FillProps {
  vehicleId?: string
  /** El que se corrige: conserva las preguntas que tenía. */
  saved?: ChecklistPage
  templates: ChecklistTemplate[]
  onDone: () => void
}

function Fill({ vehicleId, saved, templates, onDone }: FillProps) {
  const { data, units, today, attach, refresh } = useFleet()
  const form = useRef<HTMLFormElement>(null)
  const before = saved?.checklist
  const [id] = useState(() => before?.id ?? newId())
  const [selectedId, setSelectedId] = useState(
    // Quien maneja un solo vehículo no tiene que elegirlo.
    before?.vehicleId ?? vehicleId ?? (units.length === 1 ? units[0]?.vehicle.id : null) ?? null,
  )
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const [formId, setFormId] = useState(before ? before.formId : (templates[0]?.id ?? null))
  const template = templates.find((t) => t.id === formId)
  const questions = saved?.questions ?? template?.questions ?? []
  const [answers, setAnswers] = useState<Answers>(before?.answers ?? {})
  const [odometer, setOdometer] = useState(before?.odometer ?? null)
  const [doneOn, setDoneOn] = useState(before?.doneOn ?? today)
  const [time, setTime] = useState(before?.time ?? null)
  const [driverId, setDriverId] = useState(before?.driverId ?? null)
  const [note, setNote] = useState(before?.note ?? '')
  const [files, setFiles] = useState<File[]>([])
  const [submitted, setSubmitted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')

  const missing = missingAnswers(questions, answers)
  const answered = questions.filter((q) => isAnswered(q, answers)).length
  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    odometer: !before && odometerError(odometer, unit?.vehicle, doneOn, today),
    doneOn:
      (!isValidISODate(doneOn) && 'Elige una fecha') ||
      (doneOn > today && doneOn !== before?.doneOn && 'La fecha no puede ser futura'),
    time:
      doneOn === today &&
      time !== null &&
      time !== before?.time &&
      time > currentTime() &&
      'La hora no puede ser futura',
  }
  const people = [
    { value: NOBODY, label: 'Sin indicar' },
    ...data.people.map((p) => ({ value: p.id, label: p.name })),
  ]
  if (driverId && !data.people.some((p) => p.id === driverId)) {
    people.push({ value: driverId, label: saved?.driver || 'Persona inactiva' })
  }

  const run = async (task: () => Promise<void>, message: string) => {
    setBusy(true)
    setFailure('')
    try {
      await task()
    } catch (reason) {
      setFailure(serverError(reason))
      setBusy(false)
      return false
    }
    refresh()
    toast.success(message, { description: unit?.vehicle.plate })
    onDone()
    return true
  }

  /** En una lista larga, lleva a lo que falta. */
  const show = (selector: string) =>
    form.current?.querySelector(selector)?.scrollIntoView({ block: 'center' })

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (busy) return
    if (errors.vehicle || !unit) return show('[data-part="vehicle"]')
    if (missing[0]) return show(`[data-question="${CSS.escape(missing[0].id)}"]`)
    if (errors.odometer || errors.doneOn || errors.time) return show('[data-part="when"]')
    const done = await run(
      () =>
        saveChecklist({
          id,
          vehicleId: unit.vehicle.id,
          formId,
          doneOn,
          time,
          odometer,
          driverId,
          note: note.trim() || null,
          answers,
        }),
      saved ? 'Checklist corregido' : 'Checklist registrado',
    )
    if (done) attach(id, files)
  }

  return (
    <form ref={form} onSubmit={(event) => void submit(event)} noValidate>
      <div className="space-y-5 p-5">
        {saved ? (
          <p className="rounded-lg border border-line bg-canvas px-3 py-2.5 text-sm text-ink">
            {saved.title}
            <span className="text-ink-secondary"> · {saved.vehicle}</span>
          </p>
        ) : (
          <div data-part="vehicle" className="space-y-4">
            <Field label="Vehículo" error={submitted && errors.vehicle}>
              {(control) => (
                <VehiclePicker
                  {...control}
                  units={units}
                  value={selectedId}
                  onChange={setSelectedId}
                />
              )}
            </Field>
            {templates.length > 1 ? (
              <Field label="Formulario" hint={template?.description}>
                {(control) => (
                  <Select
                    id={control.id}
                    value={formId ?? ''}
                    options={templates.map((t) => ({ value: t.id, label: t.title }))}
                    onValueChange={(next) => {
                      setFormId(next)
                      setAnswers({})
                      setSubmitted(false)
                    }}
                  />
                )}
              </Field>
            ) : (
              template && (
                <div>
                  <p className="text-sm font-semibold text-ink">{template.title}</p>
                  <p className="text-xs text-ink-secondary">{template.description}</p>
                </div>
              )
            )}
          </div>
        )}
        {questions.map((question, i) => (
          <QuestionField
            key={question.id}
            question={question}
            number={i + 1}
            value={answers[question.id] ?? []}
            onChange={(value) => setAnswers({ ...answers, [question.id]: value })}
            error={submitted && missing.includes(question) && 'Responde esta pregunta'}
          />
        ))}
        <FilesField
          entryIds={[id]}
          pending={files}
          onAdd={(added) => setFiles([...files, ...added])}
          onDiscard={(file) => setFiles(files.filter((f) => f !== file))}
        />
        <Field
          label="Odómetro (opcional)"
          error={submitted && errors.odometer}
          warning={odometerWarning(odometer, unit?.vehicle)}
        >
          {(control) => (
            <OdometerInput
              {...control}
              distanceUnit={unit?.vehicle.distanceUnit}
              value={odometer}
              onChange={setOdometer}
            />
          )}
        </Field>
        <div data-part="when" className="grid grid-cols-2 gap-3">
          <Field label="Fecha" error={submitted && errors.doneOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={doneOn}
                max={today}
                onChange={(event) => setDoneOn(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
          <Field label="Hora (opcional)" error={submitted && errors.time}>
            {(control) => (
              <Input
                {...control}
                type="time"
                value={time ?? ''}
                onChange={(event) => setTime(event.target.value || null)}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>
        {data.people.length > 0 && (
          <Field label="Conductor (opcional)">
            {(control) => (
              <Select
                id={control.id}
                value={driverId ?? NOBODY}
                options={people}
                onValueChange={(next) => setDriverId(next === NOBODY ? null : next)}
              />
            )}
          </Field>
        )}
        <Field label="Notas (opcional)">
          {(control) => (
            <Input
              {...control}
              value={note}
              maxLength={2000}
              onChange={(event) => setNote(event.target.value)}
            />
          )}
        </Field>
        {saved?.canDelete && (
          <DeleteButton
            what="checklist"
            onDelete={() => void run(() => deleteChecklist(id), 'Checklist eliminado')}
          />
        )}
      </div>
      <FormFooter submit={saved ? 'Guardar cambios' : 'Guardar checklist'} busy={busy}>
        {failure ? (
          <p role="alert" className="text-xs text-danger">
            {failure}
          </p>
        ) : (
          <p className="text-xs tabular-nums text-ink-secondary">
            {answered} de {questions.length} respondidas
          </p>
        )}
      </FormFooter>
    </form>
  )
}
