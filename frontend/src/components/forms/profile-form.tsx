import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { LoadError } from '@/components/fleet/load-error'
import { SegmentedControl } from '@/components/fleet/segmented-control'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { Input } from '@/components/ui/input'
import { Skeleton } from '@/components/ui/skeleton'
import { deleteProfile, saveProfile } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { RIGHTS, setRight } from '@/lib/permissions'
import { serverError } from '@/lib/server-error'
import { useFleet } from '@/store/fleet-store'
import type { Permissions, Profile, ProfileForm as Draft, ProfilesPage } from '@/types/server'

interface ProfileFormProps {
  /** Sin él, crea uno. */
  profileId?: string
  onDone: () => void
}

export function ProfileForm({ profileId, onDone }: ProfileFormProps) {
  const { data, error, retry } = useServerData<ProfilesPage>('profiles')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="m-5 h-96" />
  const profile = data.profiles.find((p) => p.id === profileId)
  if (profileId && !profile) return <LoadError message="Este perfil ya no está." onRetry={retry} />
  return <LoadedForm page={data} profile={profile} onDone={onDone} />
}

/** Uno nuevo parte de lo que puede un conductor. */
function draftOf(page: ProfilesPage, profile?: Profile): Draft {
  const base = profile ?? page.profiles.find((p) => p.systemKey === 'driver')
  return {
    name: profile?.name ?? '',
    vehicleScope: base?.vehicleScope ?? 'assigned',
    dataScope: base?.dataScope ?? 'own',
    permissions: base?.permissions ?? {},
  }
}

interface LoadedFormProps {
  page: ProfilesPage
  profile?: Profile
  onDone: () => void
}

function LoadedForm({ page, profile, onDone }: LoadedFormProps) {
  const { refresh } = useFleet()
  const [draft, setDraft] = useState(() => draftOf(page, profile))
  const [submitted, setSubmitted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')
  const readOnly = profile ? !profile.canEdit : !page.canCreate
  const set = (change: Partial<Draft>) => setDraft({ ...draft, ...change })
  const error = !draft.name.trim() && 'Escribe el nombre'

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
    // Con otros permisos cambia lo que se puede ver en toda la app.
    if (profile?.mine) window.location.reload()
    refresh()
    toast.success(message, { description: draft.name.trim() })
    onDone()
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (busy || readOnly || error) return
    void run(() => saveProfile(profile?.id, draft), 'Perfil guardado')
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-5 p-5">
        {readOnly && (
          <p className="rounded-lg border border-line bg-elevated p-3 text-xs text-ink-secondary">
            {profile?.systemKey
              ? 'Los perfiles del sistema no se cambian. Crea uno nuevo para ajustar los permisos.'
              : 'Solo puedes verlo: no tienes permiso para cambiarlo.'}
          </p>
        )}
        <fieldset disabled={readOnly} className="min-w-0 space-y-5">
          <Field label="Nombre" error={submitted && error}>
            {(control) => (
              <Input
                {...control}
                autoFocus={!profile}
                value={draft.name}
                maxLength={60}
                autoComplete="off"
                onChange={(event) => set({ name: event.target.value })}
              />
            )}
          </Field>
          <div className="grid gap-4 sm:grid-cols-2">
            <Scope
              label="Vehículos que ve"
              value={draft.vehicleScope}
              onChange={(vehicleScope) => set({ vehicleScope })}
              options={[
                { value: 'all', label: 'Todos' },
                { value: 'assigned', label: 'Solo asignados' },
              ]}
            />
            <Scope
              label="Registros que ve"
              value={draft.dataScope}
              onChange={(dataScope) => set({ dataScope })}
              options={[
                { value: 'all', label: 'Todos' },
                { value: 'own', label: 'Solo los suyos' },
              ]}
            />
          </div>
          {page.groups.map((group) => (
            <RightsTable
              key={group.title}
              group={group}
              permissions={draft.permissions}
              onChange={(permissions) => set({ permissions })}
            />
          ))}
        </fieldset>
        {profile?.canDelete && (
          <DeleteButton
            what="perfil"
            warning="Solo se puede borrar si nadie lo usa."
            onDelete={() => void run(() => deleteProfile(profile.id), 'Perfil eliminado')}
          />
        )}
        {failure && (
          <p role="alert" className="text-xs text-danger">
            {failure}
          </p>
        )}
      </div>
      {!readOnly && (
        <FormFooter submit={profile ? 'Guardar cambios' : 'Crear perfil'} busy={busy} />
      )}
    </form>
  )
}

interface ScopeProps<T extends string> {
  label: string
  value: T
  onChange: (value: T) => void
  options: { value: T; label: string }[]
}

function Scope<T extends string>(props: ScopeProps<T>) {
  return (
    <div className="space-y-1.5">
      <p className="text-xs font-medium text-ink-secondary">{props.label}</p>
      <SegmentedControl {...props} />
    </div>
  )
}

interface RightsTableProps {
  group: ProfilesPage['groups'][number]
  permissions: Permissions
  onChange: (permissions: Permissions) => void
}

function RightsTable({ group, permissions, onChange }: RightsTableProps) {
  return (
    <table className="w-full table-fixed text-sm">
      <thead>
        <tr className="text-xs text-ink-secondary">
          <th scope="col" className="py-2 text-left font-semibold text-ink">
            {group.title}
          </th>
          {RIGHTS.map(({ key, label }) => (
            <th key={key} scope="col" className="w-12 py-2 text-center font-medium sm:w-16">
              {label}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {group.modules.map((module) => (
          <tr key={module.key} className="border-t border-line">
            <th scope="row" className="py-1 pr-2 text-left font-normal text-ink">
              {module.label}
            </th>
            {RIGHTS.map(({ key, label }) => (
              <td key={key} className="p-0 text-center">
                {module.viewOnly && key !== 'view' ? (
                  <span className="text-ink-muted" aria-hidden="true">
                    —
                  </span>
                ) : (
                  <label className="flex h-9 cursor-pointer items-center justify-center">
                    <span className="sr-only">{`${module.label}: ${label.toLowerCase()}`}</span>
                    <input
                      type="checkbox"
                      checked={permissions[module.key]?.[key] ?? false}
                      onChange={(event) =>
                        onChange(setRight(permissions, module.key, key, event.target.checked))
                      }
                      className="size-4 accent-cyan"
                    />
                  </label>
                )}
              </td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  )
}
