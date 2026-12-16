import { useState, type FormEvent, type ReactNode } from 'react'
import { LoadError } from '@/components/fleet/load-error'
import { Panel } from '@/components/fleet/panel'
import { Checkbox } from '@/components/forms/checkbox'
import { Field } from '@/components/forms/field'
import { NumberInput } from '@/components/forms/number-input'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { SaveBar } from '@/components/settings/save-bar'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { saveSettings } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { serverError } from '@/lib/server-error'
import type { Option, SettingsPage, SettingsValues } from '@/types/server'

/** Para avisar que se guardó después de recargar. */
export const SAVED_KEY = 'mantalia:settings-saved'

const AVERAGE_DISPLAY = [
  { value: 'cycle_end', label: 'El repostaje que cierra el ciclo' },
  { value: 'cycle_start', label: 'El repostaje que abre el ciclo' },
]

export function AccountSettings() {
  const { data, error, retry } = useServerData<SettingsPage>('settings')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />
  return <SettingsForm page={data} />
}

/** Mientras se edita, un número puede quedar vacío. */
type Draft = Omit<SettingsValues, 'advanceDays' | 'advanceDistance'> & {
  advanceDays: number | null
  advanceDistance: number | null
}
/** Los que se eligen de una lista. */
type Choice = {
  [K in keyof SettingsValues]: SettingsValues[K] extends string ? K : never
}[keyof SettingsValues]

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <fieldset className="min-w-0 border-t border-line px-5 py-5">
      <legend className="sr-only">{title}</legend>
      <p aria-hidden="true" className="mb-4 text-sm font-semibold text-ink">
        {title}
      </p>
      <div className="grid items-start gap-x-4 gap-y-4 sm:grid-cols-2 xl:grid-cols-3">
        {children}
      </div>
    </fieldset>
  )
}

function SettingsForm({ page }: { page: SettingsPage }) {
  const [draft, setDraft] = useState<Draft>(page.values)
  const [submitted, setSubmitted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')
  const set = (change: Partial<Draft>) => setDraft({ ...draft, ...change })
  const errors = {
    name: !draft.name.trim() && 'Escribe el nombre',
    currency:
      !/^[a-z]{3}$/i.test(draft.currency.trim()) && 'Usa el código de 3 letras: COP, USD, EUR…',
    days: (draft.advanceDays === null || draft.advanceDays > 365) && 'Escribe un número de 0 a 365',
    distance:
      (draft.advanceDistance === null || draft.advanceDistance > 100_000) &&
      'Escribe un número de 0 a 100.000',
  }

  const submit = async (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    const { advanceDays, advanceDistance } = draft
    if (busy || advanceDays === null || advanceDistance === null) return
    if (Object.values(errors).some(Boolean)) return
    setBusy(true)
    setFailure('')
    try {
      await saveSettings({ ...draft, advanceDays, advanceDistance })
    } catch (error) {
      setFailure(serverError(error))
      setBusy(false)
      return
    }
    // Los formatos de toda la app se crean al cargarla.
    sessionStorage.setItem(SAVED_KEY, '1')
    window.location.reload()
  }

  const choice = (key: Choice, label: string, options: Option[], hint?: string) => (
    <Field label={label} hint={hint}>
      {({ id }) => (
        <Select
          id={id}
          value={draft[key]}
          options={options}
          onValueChange={(value) => set({ [key]: value })}
        />
      )}
    </Field>
  )

  return (
    <form onSubmit={(event) => void submit(event)} noValidate>
      <Panel title="Cuenta, unidades y formatos" description="Se aplica a todos los usuarios.">
        <Group title="Cuenta">
          <Field label="Nombre" error={submitted && errors.name}>
            {(control) => (
              <Input
                {...control}
                value={draft.name}
                maxLength={120}
                autoComplete="off"
                onChange={(event) => set({ name: event.target.value })}
              />
            )}
          </Field>
          <Field label="País" hint="Al cambiarlo se proponen su moneda y su zona horaria.">
            {({ id }) => (
              <Select
                id={id}
                value={draft.country}
                options={page.countries.map((c) => ({ value: c.code, label: c.name }))}
                onValueChange={(code) => {
                  const country = page.countries.find((c) => c.code === code)
                  if (!country) return
                  const { currency, timeZone } = country
                  set({ country: code, currency, timeZone })
                }}
              />
            )}
          </Field>
          <Field
            label="Moneda"
            error={submitted && errors.currency}
            hint="Los montos registrados no se convierten."
          >
            {(control) => (
              <Input
                {...control}
                value={draft.currency}
                maxLength={3}
                autoComplete="off"
                onChange={(event) => set({ currency: event.target.value.toUpperCase() })}
              />
            )}
          </Field>
          {choice(
            'timeZone',
            'Zona horaria',
            page.timeZones.map((z) => ({ value: z, label: z.replaceAll('_', ' ') })),
          )}
        </Group>

        <Group title="Unidades">
          {choice('volumeUnit', 'Combustibles líquidos', page.volumeUnits)}
          {choice('gasUnit', 'Gas (GLP y GNC)', page.gasUnits)}
          {choice('consumptionUnit', 'Consumo', page.consumptionUnits)}
          {choice('averageDisplay', 'Mostrar el consumo en', AVERAGE_DISPLAY)}
        </Group>

        <Group title="Avisos">
          <Field
            label="Días de anticipación"
            error={submitted && errors.days}
            hint="Para mantenimientos, documentos y licencias."
          >
            {(control) => (
              <NumberInput
                {...control}
                unit="days"
                value={draft.advanceDays}
                onChange={(advanceDays) => set({ advanceDays })}
              />
            )}
          </Field>
          <Field
            label="Distancia de anticipación"
            error={submitted && errors.distance}
            hint="En la unidad de cada vehículo: km, millas u horas."
          >
            {(control) => (
              <NumberInput
                {...control}
                value={draft.advanceDistance}
                onChange={(advanceDistance) => set({ advanceDistance })}
              />
            )}
          </Field>
        </Group>

        <Group title="Formatos">
          {choice('dateFormat', 'Fechas', page.dateFormats)}
          {choice('numberFormat', 'Números', page.numberFormats)}
          {choice('currencyDisplay', 'Dinero', page.currencyDisplays)}
          <div>
            <Checkbox
              checked={draft.showMoneyDecimals}
              onChange={(showMoneyDecimals) => set({ showMoneyDecimals })}
            >
              Mostrar centavos
            </Checkbox>
            <Checkbox
              checked={draft.threeDecimalVolume}
              onChange={(threeDecimalVolume) => set({ threeDecimalVolume })}
            >
              Cantidades con 3 decimales
            </Checkbox>
          </div>
        </Group>
        <SaveBar label="Guardar cambios" busy={busy} failure={failure} />
      </Panel>
    </form>
  )
}
