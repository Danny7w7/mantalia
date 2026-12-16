import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { LoadError } from '@/components/fleet/load-error'
import { Panel } from '@/components/fleet/panel'
import { Checkbox } from '@/components/forms/checkbox'
import { Field } from '@/components/forms/field'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { SaveBar } from '@/components/settings/save-bar'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { changePassword, deleteMe, saveMe } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { serverError } from '@/lib/server-error'
import { useFleet } from '@/store/fleet-store'
import type { MePage, Person } from '@/types/server'

export function MyUser() {
  const { data, error, retry } = useServerData<MePage>('me')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />
  return (
    <div className="grid items-start gap-5 lg:grid-cols-2">
      <PersonalData person={data.person} />
      <div className="space-y-5">
        <Password />
        <DeleteUser owned={data.owned} />
      </div>
    </div>
  )
}

/** Guarda sin cerrar la página: dice si salió bien y deja el error a la vista. */
function useSaving() {
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')
  const run = async (task: () => Promise<void>): Promise<boolean> => {
    setBusy(true)
    setFailure('')
    try {
      await task()
      return true
    } catch (error) {
      setFailure(serverError(error))
      return false
    } finally {
      setBusy(false)
    }
  }
  return { busy, failure, run }
}

function PersonalData({ person }: { person: Person }) {
  const { refresh } = useFleet()
  const { busy, failure, run } = useSaving()
  const [draft, setDraft] = useState(person)
  const [submitted, setSubmitted] = useState(false)
  const set = (change: Partial<Person>) => setDraft({ ...draft, ...change })
  const errors = {
    name: !draft.name.trim() && 'Escribe tu nombre',
    email: !/^\S+@\S+\.\S+$/.test(draft.email.trim()) && 'Escribe un correo válido',
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (busy || errors.name || errors.email) return
    if (!(await run(() => saveMe(draft)))) return
    toast.success('Tus datos se guardaron')
    refresh()
  }

  return (
    <form onSubmit={(event) => void submit(event)} noValidate>
      <Panel title="Datos personales">
        <div className="grid items-end gap-x-3 gap-y-4 border-t border-line p-5 sm:grid-cols-2">
          <Field label="Nombre" error={submitted && errors.name} className="sm:col-span-2">
            {(control) => (
              <Input
                {...control}
                value={draft.name}
                maxLength={120}
                autoComplete="name"
                onChange={(event) => set({ name: event.target.value })}
              />
            )}
          </Field>
          <Field
            label="Correo"
            error={submitted && errors.email}
            hint="Con este correo entras a Mantalia."
            className="sm:col-span-2"
          >
            {(control) => (
              <Input
                {...control}
                type="email"
                value={draft.email}
                maxLength={200}
                autoComplete="email"
                onChange={(event) => set({ email: event.target.value })}
              />
            )}
          </Field>
          <Field label="Teléfono (opcional)">
            {(control) => (
              <Input
                {...control}
                type="tel"
                value={draft.phone}
                maxLength={40}
                autoComplete="tel"
                onChange={(event) => set({ phone: event.target.value })}
                className="tabular-nums"
              />
            )}
          </Field>
          <Field label="Número de licencia (opcional)">
            {(control) => (
              <Input
                {...control}
                value={draft.licenseNumber}
                maxLength={40}
                autoComplete="off"
                onChange={(event) => set({ licenseNumber: event.target.value })}
                className="tabular-nums"
              />
            )}
          </Field>
          <Field label="Categoría (opcional)">
            {(control) => (
              <Input
                {...control}
                value={draft.licenseCategory}
                maxLength={40}
                autoComplete="off"
                onChange={(event) => set({ licenseCategory: event.target.value.toUpperCase() })}
              />
            )}
          </Field>
          <Field label="Vence la licencia (opcional)">
            {(control) => (
              <Input
                {...control}
                type="date"
                value={draft.licenseExpiresOn ?? ''}
                onChange={(event) => set({ licenseExpiresOn: event.target.value || null })}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>
        <SaveBar label="Guardar cambios" busy={busy} failure={failure} />
      </Panel>
    </form>
  )
}

const EMPTY = { current: '', password: '', repeated: '' }

function Password() {
  const { busy, failure, run } = useSaving()
  const [draft, setDraft] = useState(EMPTY)
  const [submitted, setSubmitted] = useState(false)
  const errors = {
    current: !draft.current && 'Escribe tu contraseña actual',
    password: draft.password.length < 8 && 'Usa al menos 8 caracteres',
    repeated: draft.repeated !== draft.password && 'Las contraseñas no coinciden',
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (busy || Object.values(errors).some(Boolean)) return
    if (!(await run(() => changePassword(draft.current, draft.password)))) return
    toast.success('Contraseña cambiada', { description: 'Se cerraron tus otras sesiones.' })
    setDraft(EMPTY)
    setSubmitted(false)
  }

  const field = (key: keyof typeof EMPTY, label: string, autoComplete: string) => (
    <Field
      label={label}
      error={submitted && errors[key]}
      className={key === 'current' ? 'sm:col-span-2' : undefined}
    >
      {(control) => (
        <Input
          {...control}
          type="password"
          value={draft[key]}
          autoComplete={autoComplete}
          onChange={(event) => setDraft({ ...draft, [key]: event.target.value })}
        />
      )}
    </Field>
  )

  return (
    <form onSubmit={(event) => void submit(event)} noValidate>
      <Panel title="Contraseña">
        <div className="grid items-start gap-x-3 gap-y-4 border-t border-line p-5 sm:grid-cols-2">
          {field('current', 'Contraseña actual', 'current-password')}
          {field('password', 'Contraseña nueva', 'new-password')}
          {field('repeated', 'Repite la nueva', 'new-password')}
        </div>
        <SaveBar label="Cambiar contraseña" busy={busy} failure={failure} secondary />
      </Panel>
    </form>
  )
}

function DeleteUser({ owned }: { owned: string[] }) {
  const { busy, failure, run } = useSaving()
  const [open, setOpen] = useState(false)
  const [password, setPassword] = useState('')
  const [understood, setUnderstood] = useState(false)

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    if (busy || !password || !understood) return
    if (await run(() => deleteMe(password))) window.location.assign('/')
  }

  return (
    <Panel
      title="Borrar mi usuario"
      description="No se puede deshacer."
      actions={
        !open && (
          <Button size="sm" className="text-danger" onClick={() => setOpen(true)}>
            Borrar…
          </Button>
        )
      }
    >
      {open && (
        <form
          onSubmit={(event) => void submit(event)}
          noValidate
          className="space-y-4 border-t border-line p-5"
        >
          {owned.length > 0 ? (
            <p className="text-sm text-ink">
              También se {owned.length === 1 ? 'borra la cuenta' : 'borran las cuentas'}{' '}
              <strong className="font-semibold">{owned.join(', ')}</strong> con todos sus vehículos,
              registros, usuarios y archivos.
            </p>
          ) : (
            <p className="text-sm text-ink">
              Dejas de entrar a Mantalia. Los registros que hiciste se conservan en sus cuentas.
            </p>
          )}
          <Field label="Tu contraseña">
            {(control) => (
              <Input
                {...control}
                type="password"
                value={password}
                autoComplete="current-password"
                onChange={(event) => setPassword(event.target.value)}
              />
            )}
          </Field>
          <Checkbox checked={understood} onChange={setUnderstood}>
            Entiendo que no se puede deshacer
          </Checkbox>
          {failure && (
            <p role="alert" className="text-xs text-danger">
              {failure}
            </p>
          )}
          <div className="flex justify-end gap-3">
            <Button variant="ghost" onClick={() => setOpen(false)}>
              Cancelar
            </Button>
            <Button
              type="submit"
              className="text-danger"
              disabled={busy || !password || !understood}
            >
              {busy ? 'Borrando…' : 'Borrar mi usuario'}
            </Button>
          </div>
        </form>
      )}
    </Panel>
  )
}
