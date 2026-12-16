import { ChevronDown } from 'lucide-react'
import { useState } from 'react'
import { Checkbox } from '@/components/forms/checkbox'
import { Field } from '@/components/forms/field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { OFFLINE } from '@/data/api'
import { useFleet } from '@/store/fleet-store'
import type { Member, MemberForm, ProfileOption } from '@/types/server'

export type PersonErrors = Partial<Record<'name' | 'email' | 'profile', string | false>>

interface FieldsProps {
  draft: MemberForm
  set: (change: Partial<MemberForm>) => void
  errors: PersonErrors
  /** Quien se edita. */
  member?: Member
}

type TextKey = 'documentId' | 'phone' | 'licenseNumber'

export function PersonalFields({ draft, set, errors, member }: FieldsProps) {
  const text = (key: TextKey, label: string, type = 'text') => (
    <Field label={label}>
      {(control) => (
        <Input
          {...control}
          type={type}
          value={draft[key]}
          maxLength={40}
          autoComplete="off"
          onChange={(event) => set({ [key]: event.target.value })}
          className="tabular-nums"
        />
      )}
    </Field>
  )
  return (
    <div className="grid grid-cols-2 items-end gap-x-3 gap-y-4">
      <Field label="Nombre" error={errors.name} className="col-span-2">
        {(control) => (
          <Input
            {...control}
            // La ficha llega después de abrirse el diálogo: `data-autofocus` ya no la alcanza.
            autoFocus={!member}
            value={draft.name}
            maxLength={120}
            autoComplete="off"
            onChange={(event) => set({ name: event.target.value })}
          />
        )}
      </Field>
      {text('documentId', 'Documento (opcional)')}
      {text('phone', 'Teléfono (opcional)', 'tel')}
      {!OFFLINE && (
        <Field
          label={draft.invite ? 'Correo' : 'Correo (opcional)'}
          error={errors.email}
          hint={member?.access === 'yes' && 'Cambiarlo aquí no cambia el correo con el que entra.'}
          className="col-span-2"
        >
          {(control) => (
            <Input
              {...control}
              type="email"
              value={draft.email}
              maxLength={200}
              autoComplete="off"
              onChange={(event) => set({ email: event.target.value })}
            />
          )}
        </Field>
      )}
      <Field label="Licencia (opcional)">
        {(control) => (
          <Input
            {...control}
            value={draft.licenseCategory}
            placeholder="Categoría"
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
      {!OFFLINE && text('licenseNumber', 'Número de licencia (opcional)')}
    </div>
  )
}

interface AccessFieldsProps extends FieldsProps {
  profiles: ProfileOption[]
  startOpen: boolean
}

/** Si entra a la app, qué puede hacer y qué vehículos ve. */
export function AccessFields({
  draft,
  set,
  errors,
  member,
  profiles,
  startOpen,
}: AccessFieldsProps) {
  const [toggled, setToggled] = useState(startOpen)
  const open = toggled || Boolean(errors.profile)
  return (
    <div className="border-t border-line pt-4">
      <Button
        variant="ghost"
        className="w-full justify-between px-0 text-ink hover:bg-transparent"
        aria-expanded={open}
        onClick={() => setToggled(!open)}
      >
        Acceso a Mantalia
        <ChevronDown className={open ? 'rotate-180' : undefined} aria-hidden="true" />
      </Button>
      {open && (
        <div className="mt-2 space-y-5">
          {member?.isOwner ? (
            <p className="text-xs text-ink-secondary">
              Es el dueño de la cuenta: siempre es administrador y está activo.
            </p>
          ) : (
            <ProfilePicker
              value={draft.profileId}
              onChange={(profileId) => set({ profileId })}
              profiles={profiles.filter((p) => p.grantable)}
              error={errors.profile}
            />
          )}
          {profiles.find((p) => p.id === draft.profileId)?.assigned && (
            <VehiclePicker
              value={draft.vehicles}
              onChange={(vehicles) => set({ vehicles })}
              member={member}
            />
          )}
          <EntryFields draft={draft} set={set} member={member} />
        </div>
      )}
    </div>
  )
}

interface ProfilePickerProps {
  value: string
  onChange: (id: string) => void
  profiles: ProfileOption[]
  error?: string | false
}

function ProfilePicker({ value, onChange, profiles, error }: ProfilePickerProps) {
  return (
    <fieldset>
      <legend className="mb-2 text-xs font-medium text-ink-secondary">Perfil de acceso</legend>
      <div className="grid gap-2 sm:grid-cols-2">
        {profiles.map((profile) => (
          <label
            key={profile.id}
            className="flex cursor-pointer items-start gap-2.5 rounded-lg border border-line p-3 transition-colors hover:border-line-strong has-[:checked]:border-cyan"
          >
            <input
              type="radio"
              name="profile"
              checked={profile.id === value}
              onChange={() => onChange(profile.id)}
              className="mt-0.5 size-4 shrink-0 accent-cyan"
            />
            <span className="min-w-0">
              <span className="block text-sm font-medium text-ink">{profile.name}</span>
              <span className="block text-xs text-ink-secondary">{profile.description}</span>
            </span>
          </label>
        ))}
      </div>
      {error && (
        <p role="alert" className="mt-1.5 text-xs text-danger">
          {error}
        </p>
      )}
    </fieldset>
  )
}

interface VehiclePickerProps {
  value: string[]
  onChange: (ids: string[]) => void
  member?: Member
}

function VehiclePicker({ value, onChange, member }: VehiclePickerProps) {
  const { data } = useFleet()
  const vehicles = [
    ...data.vehicles.map((v) => ({ id: v.id, label: v.plate })),
    ...data.inactiveVehicles.map((v) => ({ id: v.id, label: `${v.plate} (inactivo)` })),
  ]
  const rented = data.vehicles.find((v) => member && v.driverId === member.id)
  return (
    <fieldset>
      <legend className="text-xs font-medium text-ink-secondary">Vehículos que puede ver</legend>
      {vehicles.length === 0 ? (
        <p className="mt-1.5 text-xs text-ink-secondary">Aún no hay vehículos.</p>
      ) : (
        <div className="scrollbar-slim mt-1 grid max-h-48 grid-cols-2 gap-x-3 overflow-y-auto sm:grid-cols-3">
          {vehicles.map(({ id, label }) => (
            <Checkbox
              key={id}
              checked={value.includes(id)}
              onChange={(checked) =>
                onChange(checked ? [...value, id] : value.filter((other) => other !== id))
              }
            >
              {label}
            </Checkbox>
          ))}
        </div>
      )}
      {rented && !value.includes(rented.id) && (
        <p className="mt-1.5 text-xs text-warning">
          Tiene {rented.plate} por contrato, pero no lo verá en la app hasta que lo marques.
        </p>
      )}
    </fieldset>
  )
}

function EntryFields({ draft, set, member }: Omit<FieldsProps, 'errors'>) {
  const pending = member?.access === 'pending'
  return (
    <div className="space-y-2">
      {member?.access === 'yes' ? (
        <p className="text-xs text-ink-secondary">Ya entra a Mantalia con su correo.</p>
      ) : (
        <div>
          <Checkbox checked={draft.invite} onChange={(invite) => set({ invite })}>
            {pending ? 'Volver a enviarle la invitación' : 'Enviarle el acceso por correo'}
          </Checkbox>
          <p className="text-xs text-ink-secondary">
            {pending
              ? 'Aún no ha creado su contraseña.'
              : 'Si no lo marcas, queda solo como conductor para los registros.'}
          </p>
        </div>
      )}
      {member && !member.isOwner && !member.isMe && (
        <div>
          <Checkbox checked={draft.active} onChange={(active) => set({ active })}>
            Activo
          </Checkbox>
          <p className="text-xs text-ink-secondary">
            Si lo desmarcas, no puede entrar ni se puede elegir en los registros.
          </p>
        </div>
      )}
    </div>
  )
}
