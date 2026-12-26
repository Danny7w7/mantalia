import { ChevronDown } from 'lucide-react'
import { useState } from 'react'
import { Checkbox } from '@/components/forms/checkbox'
import { Field } from '@/components/forms/field'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Select } from '@/components/ui/select'
import { isValidISODate } from '@/lib/dates'
import { plural } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'
import type { Option, Report } from '@/types/server'

const SCOPES: Option[] = [
  { value: 'all', label: 'Todos los vehículos' },
  { value: 'active', label: 'Solo los activos' },
  { value: 'inactive', label: 'Solo los inactivos' },
]

const GROUPS: Option[] = [
  { value: 'month', label: 'Mes' },
  { value: 'vehicle', label: 'Vehículo' },
  { value: 'all', label: 'Todo junto' },
]

interface ReportFiltersProps {
  report: Report
  params: URLSearchParams
  onChange: (change: (params: URLSearchParams) => void) => void
}

/** Un grupo de vehículos, o uno o varios elegidos. */
function VehicleFilter({ params, onChange }: Omit<ReportFiltersProps, 'report'>) {
  const { data } = useFleet()
  const picked = params.getAll('vehicle')
  const scope = params.get('scope') || 'all'
  const vehicles = [
    ...data.vehicles.map((v) => ({ id: v.id, label: v.plate })),
    ...data.inactiveVehicles.map((v) => ({ id: v.id, label: `${v.plate} (inactivo)` })),
  ]
  const label =
    picked.length > 1
      ? plural(picked.length, 'vehículo', 'vehículos')
      : picked.length === 1
        ? (vehicles.find((v) => v.id === picked[0])?.label ?? '1 vehículo')
        : SCOPES.find((s) => s.value === scope)?.label
  return (
    <Field label="Vehículos">
      {({ id }) => (
        <Popover>
          <PopoverTrigger asChild>
            <Button id={id} className="h-10 w-full justify-between bg-canvas px-3 font-normal">
              <span className="truncate">{label}</span>
              <ChevronDown className="text-ink-secondary" aria-hidden="true" />
            </Button>
          </PopoverTrigger>
          <PopoverContent align="start" className="max-h-80 w-64 overflow-y-auto p-3">
            <div role="group" aria-label="Grupo de vehículos" className="space-y-1">
              {SCOPES.map((option) => (
                <button
                  key={option.value}
                  type="button"
                  aria-pressed={picked.length === 0 && option.value === scope}
                  className="flex min-h-9 w-full items-center rounded-md px-2 text-sm text-ink hover:bg-line aria-pressed:text-cyan"
                  onClick={() =>
                    onChange((next) => {
                      next.delete('vehicle')
                      next.set('scope', option.value)
                    })
                  }
                >
                  {option.label}
                </button>
              ))}
            </div>
            <p className="mb-2 mt-3 border-t border-line px-2 pt-3 text-xs text-ink-secondary">
              O elige uno o varios
            </p>
            <div className="space-y-2 px-2">
              {vehicles.map((vehicle) => (
                <Checkbox
                  key={vehicle.id}
                  checked={picked.includes(vehicle.id)}
                  onChange={(checked) =>
                    onChange((next) => {
                      next.delete('scope')
                      next.delete('vehicle')
                      const rest = picked.filter((id) => id !== vehicle.id)
                      for (const id of checked ? [...rest, vehicle.id] : rest) {
                        next.append('vehicle', id)
                      }
                    })
                  }
                >
                  {vehicle.label}
                </Checkbox>
              ))}
            </div>
          </PopoverContent>
        </Popover>
      )}
    </Field>
  )
}

/** Los filtros viven en la dirección: se pueden guardar y compartir. */
export function ReportFilters({ report, params, onChange }: ReportFiltersProps) {
  const extra = [
    { key: 'member', label: 'Conductor', options: report.members },
    { key: 'reason', label: 'Motivo', options: report.reasons },
    { key: 'place', label: 'Lugar', options: report.places },
  ].filter(({ options }) => options.length > 0)
  const used = extra.filter(({ key }) => params.get(key)).length
  const [open, setOpen] = useState(used > 0)
  const period = params.get('period') || 'current_month'
  const set = (key: string, value: string) =>
    onChange((next) => {
      if (value) next.set(key, value)
      else next.delete(key)
    })

  return (
    <div className="space-y-3 rounded-xl border border-line bg-surface p-4">
      <div className="grid grid-cols-2 items-end gap-3 lg:grid-cols-4">
        <Field label="Periodo">
          {({ id }) => (
            <Select
              id={id}
              value={period}
              options={report.presets}
              onValueChange={(value) =>
                onChange((next) => {
                  next.set('period', value)
                  next.delete('from')
                  next.delete('to')
                  if (value === 'custom') {
                    next.set('from', report.from)
                    next.set('to', report.to)
                  }
                })
              }
            />
          )}
        </Field>
        {period === 'custom' &&
          (['from', 'to'] as const).map((key) => (
            <Field key={key} label={key === 'from' ? 'Desde' : 'Hasta'}>
              {(control) => (
                <Input
                  {...control}
                  type="date"
                  // Sin controlar: mientras se escribe una fecha todavía no es válida.
                  defaultValue={params.get(key) ?? ''}
                  onChange={(event) => {
                    const { value } = event.target
                    if (value === '' || isValidISODate(value)) set(key, value)
                  }}
                  className="tabular-nums"
                />
              )}
            </Field>
          ))}
        <VehicleFilter params={params} onChange={onChange} />
        {report.canGroup && (
          <Field label="Agrupar por">
            {({ id }) => (
              <Select
                id={id}
                value={params.get('group') || 'month'}
                options={GROUPS}
                onValueChange={(value) => set('group', value)}
              />
            )}
          </Field>
        )}
        {extra.length > 0 && (
          <Button
            variant="ghost"
            className="justify-self-start"
            aria-expanded={open}
            onClick={() => setOpen(!open)}
          >
            Más filtros{used > 0 && ` (${used})`}
            <ChevronDown className={open ? 'rotate-180' : undefined} aria-hidden="true" />
          </Button>
        )}
      </div>
      {report.hasPurchases && (
        <Checkbox
          checked={params.get('purchases') === '1'}
          onChange={(checked) => set('purchases', checked ? '1' : '')}
        >
          Contar la compra de vehículos como costo
        </Checkbox>
      )}
      {open && extra.length > 0 && (
        <div className="grid grid-cols-2 gap-3 border-t border-line pt-3 lg:grid-cols-4">
          {extra.map(({ key, label, options }) => (
            <Field key={key} label={label}>
              {({ id }) => (
                <Select
                  id={id}
                  value={params.get(key) || 'all'}
                  options={[{ value: 'all', label: 'Todos' }, ...options]}
                  onValueChange={(value) => set(key, value === 'all' ? '' : value)}
                />
              )}
            </Field>
          ))}
        </div>
      )}
    </div>
  )
}
