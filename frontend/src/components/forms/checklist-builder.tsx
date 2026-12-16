import { ArrowDown, ArrowUp, Plus, Trash2 } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { LoadError } from '@/components/fleet/load-error'
import { Checkbox } from '@/components/forms/checkbox'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { Textarea } from '@/components/ui/textarea'
import { deleteChecklistForm, saveChecklistForm } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { hasOptions, questionErrors, splitOptions } from '@/lib/checklist'
import { newId } from '@/lib/id'
import { serverError } from '@/lib/server-error'
import { useFleet } from '@/store/fleet-store'
import type { ChecklistTemplate, ChecklistTemplatesPage, Question } from '@/types/server'

/** Una pregunta mientras se edita: `text` son las opciones tal como se escriben. */
interface Draft extends Question {
  text: string
}

const toDraft = (question: Question): Draft => ({ ...question, text: question.options.join('\n') })

const newQuestion = () =>
  toDraft({
    id: newId(),
    label: '',
    kind: 'radio',
    required: true,
    options: ['Bien', 'Con problemas'],
  })

interface ChecklistBuilderProps {
  /** Sin él, crea uno. */
  formId?: string
  onDone: () => void
}

/** Armar un formulario: sus preguntas y cómo se responde cada una. */
export function ChecklistBuilder({ formId, onDone }: ChecklistBuilderProps) {
  const { data, error, retry } = useServerData<ChecklistTemplatesPage>('checklist-forms')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="m-5 h-80" />
  const form = data.forms.find((f) => f.id === formId)
  if (formId && !form) return <LoadError message="Este formulario ya no está." onRetry={retry} />
  return <LoadedBuilder page={data} form={form} onDone={onDone} />
}

interface LoadedBuilderProps {
  page: ChecklistTemplatesPage
  form?: ChecklistTemplate
  onDone: () => void
}

function LoadedBuilder({ page, form, onDone }: LoadedBuilderProps) {
  const { refresh } = useFleet()
  const [title, setTitle] = useState(form?.title ?? '')
  const [description, setDescription] = useState(form?.description ?? '')
  const [active, setActive] = useState(form?.active ?? true)
  const [drafts, setDrafts] = useState(() => form?.questions.map(toDraft) ?? [newQuestion()])
  const [addedId, setAddedId] = useState('')
  const [submitted, setSubmitted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')
  const readOnly = form ? !page.canEdit : !page.canCreate

  const questions = drafts.map(({ text, ...question }) => ({
    ...question,
    options: hasOptions(question.kind) ? splitOptions(text) : [],
  }))
  const titleError = !title.trim() && 'Escribe el título'
  const errors = questionErrors(questions)
  const incomplete = Boolean(titleError) || errors.some(Boolean)

  const change = (i: number, next: Partial<Draft>) =>
    setDrafts(drafts.map((question, j) => (j === i ? { ...question, ...next } : question)))
  const move = (i: number, to: number) => {
    const next = [...drafts]
    next.splice(to, 0, ...next.splice(i, 1))
    setDrafts(next)
  }
  const add = () => {
    const question = newQuestion()
    setAddedId(question.id)
    setDrafts([...drafts, question])
  }

  const run = async (task: () => Promise<void>, message: string) => {
    setBusy(true)
    setFailure('')
    try {
      await task()
    } catch (reason) {
      setFailure(serverError(reason))
      setBusy(false)
      return
    }
    refresh()
    toast.success(message, { description: title.trim() })
    onDone()
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (busy || readOnly || incomplete) return
    void run(
      () => saveChecklistForm(form?.id, { title, description, questions, active }),
      form ? 'Formulario guardado' : 'Formulario creado',
    )
  }
  const message = failure || (submitted && incomplete && 'Revisa lo que está marcado en rojo')

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        <fieldset disabled={readOnly} className="min-w-0 space-y-4">
          <Field label="Título" error={submitted && titleError}>
            {(control) => (
              <Input
                {...control}
                autoFocus={!form}
                value={title}
                maxLength={120}
                autoComplete="off"
                placeholder="Inspección diaria"
                onChange={(event) => setTitle(event.target.value)}
              />
            )}
          </Field>
          <Field label="Descripción (opcional)">
            {(control) => (
              <Input
                {...control}
                value={description}
                maxLength={500}
                autoComplete="off"
                onChange={(event) => setDescription(event.target.value)}
              />
            )}
          </Field>
          <ol className="space-y-3">
            {drafts.map((question, i) => (
              <li key={question.id} className="space-y-3 rounded-xl border border-line p-4">
                <div className="flex items-center justify-between gap-2">
                  <p className="text-xs font-semibold tabular-nums text-ink-secondary">
                    Pregunta {i + 1}
                  </p>
                  {!readOnly && (
                    <div className="-my-2 -mr-2 flex">
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`Subir la pregunta ${i + 1}`}
                        disabled={i === 0}
                        onClick={() => move(i, i - 1)}
                      >
                        <ArrowUp />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`Bajar la pregunta ${i + 1}`}
                        disabled={i === drafts.length - 1}
                        onClick={() => move(i, i + 1)}
                      >
                        <ArrowDown />
                      </Button>
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`Quitar la pregunta ${i + 1}`}
                        disabled={drafts.length === 1}
                        onClick={() => setDrafts(drafts.filter((q) => q !== question))}
                      >
                        <Trash2 />
                      </Button>
                    </div>
                  )}
                </div>
                <Field
                  label="Qué se pregunta"
                  error={submitted && !question.label.trim() && errors[i]}
                >
                  {(control) => (
                    <Input
                      {...control}
                      autoFocus={question.id === addedId}
                      value={question.label}
                      maxLength={300}
                      autoComplete="off"
                      onChange={(event) => change(i, { label: event.target.value })}
                    />
                  )}
                </Field>
                <Field label="Cómo se responde">
                  {(control) => (
                    <Select
                      id={control.id}
                      value={question.kind}
                      options={page.kinds}
                      disabled={readOnly}
                      onValueChange={(kind) => change(i, { kind })}
                    />
                  )}
                </Field>
                {hasOptions(question.kind) && (
                  <Field
                    label="Opciones, una por línea"
                    error={submitted && Boolean(question.label.trim()) && errors[i]}
                  >
                    {(control) => (
                      <Textarea
                        {...control}
                        rows={Math.max(2, question.text.split('\n').length)}
                        value={question.text}
                        onChange={(event) => change(i, { text: event.target.value })}
                      />
                    )}
                  </Field>
                )}
                <Checkbox
                  checked={question.required}
                  onChange={(required) => change(i, { required })}
                >
                  Hay que responderla
                </Checkbox>
              </li>
            ))}
          </ol>
          {!readOnly && (
            <Button className="w-full" onClick={add}>
              <Plus /> Agregar pregunta
            </Button>
          )}
          {form && (
            <div>
              <Checkbox checked={active} onChange={setActive}>
                Activo
              </Checkbox>
              <p className="text-xs text-ink-secondary">
                Si lo desmarcas, ya no se puede llenar. Los checklists registrados conservan las
                preguntas que tenían, aunque cambies estas.
              </p>
            </div>
          )}
        </fieldset>
        {form && page.canDelete && form.uses === 0 && (
          <DeleteButton
            what="formulario"
            warning="No se puede deshacer."
            onDelete={() => void run(() => deleteChecklistForm(form.id), 'Formulario eliminado')}
          />
        )}
        {readOnly && failure && (
          <p role="alert" className="text-xs text-danger">
            {failure}
          </p>
        )}
      </div>
      {!readOnly && (
        <FormFooter submit={form ? 'Guardar cambios' : 'Crear formulario'} busy={busy}>
          {message && (
            <p role="alert" className="text-xs text-danger">
              {message}
            </p>
          )}
        </FormFooter>
      )}
    </form>
  )
}
