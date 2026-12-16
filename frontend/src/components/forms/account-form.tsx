import { useState, type FormEvent } from 'react'
import { LoadError } from '@/components/fleet/load-error'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { createAccount } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { serverError } from '@/lib/server-error'
import type { Option } from '@/types/server'

/** Otra cuenta para el mismo usuario. Al crearla, el panel se abre en ella. */
export function AccountForm() {
  const { data: countries, error, retry } = useServerData<Option[]>('countries')
  const [name, setName] = useState('')
  const [country, setCountry] = useState('CO')
  const [submitted, setSubmitted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!countries) return <Skeleton className="m-5 h-40" />
  const nameError = !name.trim() && 'Escribe el nombre'

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (busy || nameError) return
    setBusy(true)
    setFailure('')
    try {
      await createAccount(name, country)
    } catch (reason) {
      setFailure(serverError(reason))
      setBusy(false)
      return
    }
    // La moneda y los formatos son los de la cuenta: se vuelve a cargar todo.
    window.location.assign(import.meta.env.BASE_URL)
  }

  return (
    <form onSubmit={(event) => void submit(event)} noValidate>
      <div className="space-y-4 p-5">
        <Field label="Nombre" error={submitted && nameError}>
          {(control) => (
            <Input
              {...control}
              autoFocus
              value={name}
              maxLength={120}
              placeholder="Ej.: Flota Norte"
              autoComplete="off"
              onChange={(event) => setName(event.target.value)}
            />
          )}
        </Field>
        <Field
          label="País"
          hint="Define la moneda, la zona horaria y las unidades. Se puede cambiar después."
        >
          {({ id }) => (
            <Select id={id} value={country} options={countries} onValueChange={setCountry} />
          )}
        </Field>
        {failure && (
          <p role="alert" className="text-xs text-danger">
            {failure}
          </p>
        )}
      </div>
      <FormFooter submit="Crear cuenta" busy={busy} />
    </form>
  )
}
