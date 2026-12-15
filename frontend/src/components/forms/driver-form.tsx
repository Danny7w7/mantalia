import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { Input } from '@/components/ui/input'
import { newId } from '@/lib/id'
import { useFleet } from '@/store/fleet-store'
import type { Driver } from '@/types/fleet'

export const newDriver = (name: string, phone = ''): Driver => ({
  id: newId(),
  name: name.trim(),
  documentId: '',
  phone: phone.trim(),
  licenseCategory: '',
  licenseExpiresOn: null,
})

/** Con `driverId` edita; sin él, crea. */
export function DriverForm({ driverId, onDone }: { driverId?: string; onDone: () => void }) {
  const { data, dispatch } = useFleet()
  const known = data.drivers.find((d) => d.id === driverId)
  const [driver, setDriver] = useState<Driver>(() => known ?? newDriver(''))
  const [submitted, setSubmitted] = useState(false)
  const set = (change: Partial<Driver>) => setDriver({ ...driver, ...change })
  const error = !driver.name.trim() && 'Escribe el nombre'

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (error) return
    const saved = { ...driver, name: driver.name.trim(), phone: driver.phone.trim() }
    dispatch({ type: 'driver/saved', driver: saved })
    toast.success(known ? 'Datos del conductor guardados' : `${saved.name} ya está en la lista`, {
      description: known ? saved.name : 'Asígnale un vehículo para empezar a cobrar.',
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="grid grid-cols-2 gap-x-3 gap-y-4 p-5">
        <Field label="Nombre" error={submitted && error} className="col-span-2">
          {(control) => (
            <Input
              {...control}
              data-autofocus
              value={driver.name}
              maxLength={80}
              autoComplete="off"
              onChange={(event) => set({ name: event.target.value })}
            />
          )}
        </Field>
        <Field label="Documento (opcional)">
          {(control) => (
            <Input
              {...control}
              value={driver.documentId}
              maxLength={30}
              autoComplete="off"
              onChange={(event) => set({ documentId: event.target.value })}
              className="tabular-nums"
            />
          )}
        </Field>
        <Field label="Teléfono (opcional)">
          {(control) => (
            <Input
              {...control}
              type="tel"
              value={driver.phone}
              maxLength={30}
              autoComplete="off"
              onChange={(event) => set({ phone: event.target.value })}
              className="tabular-nums"
            />
          )}
        </Field>
        <Field label="Licencia (opcional)">
          {(control) => (
            <Input
              {...control}
              value={driver.licenseCategory}
              maxLength={10}
              autoComplete="off"
              placeholder="Categoría"
              onChange={(event) => set({ licenseCategory: event.target.value.toUpperCase() })}
            />
          )}
        </Field>
        <Field label="Vence la licencia (opcional)">
          {(control) => (
            <Input
              {...control}
              type="date"
              value={driver.licenseExpiresOn ?? ''}
              onChange={(event) => set({ licenseExpiresOn: event.target.value || null })}
              className="tabular-nums"
            />
          )}
        </Field>
      </div>
      <FormFooter submit={known ? 'Guardar cambios' : 'Guardar conductor'} />
    </form>
  )
}
