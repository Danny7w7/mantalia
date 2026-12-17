import { ChevronDown, Plus, Trash2 } from 'lucide-react'
import { useId, useState, type ReactNode } from 'react'
import { Checkbox } from '@/components/forms/checkbox'
import { ColorPicker } from '@/components/forms/color-picker'
import { DecimalInput } from '@/components/forms/decimal-input'
import { Field } from '@/components/forms/field'
import { MoneyInput } from '@/components/forms/money-input'
import { NumberInput } from '@/components/forms/number-input'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import {
  BRANDS,
  DISTANCE_UNIT_LABEL,
  FUEL_KIND_LABEL,
  options,
  OWNERSHIP_LABEL,
  VEHICLE_TYPE_LABEL,
} from '@/lib/catalog'
import { cn } from '@/lib/utils'
import type { VehicleDraft, VehicleErrors } from '@/lib/vehicle'
import type { FuelKind, VehicleDetails } from '@/types/fleet'

interface VehicleFieldsProps {
  draft: VehicleDraft
  onChange: (draft: VehicleDraft) => void
  errors: VehicleErrors
  /** Ya tiene registros: la unidad no se puede cambiar. */
  unitLocked?: boolean
}

/** Lo que identifica al vehículo. `children` va en la misma cuadrícula. */
export function VehicleMainFields({
  draft,
  onChange,
  errors,
  unitLocked,
  children,
}: VehicleFieldsProps & { children?: ReactNode }) {
  const brands = useId()
  return (
    <div className="grid grid-cols-2 gap-3">
      <Field label="Placa" error={errors.plate}>
        {(control) => (
          <Input
            {...control}
            value={draft.details.plate}
            maxLength={12}
            data-autofocus
            autoComplete="off"
            onChange={(event) =>
              onChange({
                ...draft,
                details: { ...draft.details, plate: event.target.value.toUpperCase() },
              })
            }
            className="font-mono font-semibold tabular-nums tracking-wide"
          />
        )}
      </Field>
      <Field label="Tipo">
        {({ id }) => (
          <Select
            id={id}
            value={draft.type}
            options={options(VEHICLE_TYPE_LABEL)}
            onValueChange={(type) => onChange({ ...draft, type })}
          />
        )}
      </Field>
      <Field label="Marca" error={errors.brand}>
        {(control) => (
          <>
            <Input
              {...control}
              value={draft.brand}
              maxLength={40}
              list={brands}
              onChange={(event) => onChange({ ...draft, brand: event.target.value })}
            />
            <datalist id={brands}>
              {BRANDS.map((brand) => (
                <option key={brand} value={brand} />
              ))}
            </datalist>
          </>
        )}
      </Field>
      <Field label="Modelo" error={errors.model}>
        {(control) => (
          <Input
            {...control}
            value={draft.model}
            maxLength={40}
            onChange={(event) => onChange({ ...draft, model: event.target.value })}
          />
        )}
      </Field>
      <Field label="Color" error={errors.color} className="col-span-2">
        {(control) => (
          <ColorPicker
            {...control}
            value={draft.color}
            onChange={(color) => onChange({ ...draft, color })}
          />
        )}
      </Field>
      <Field label="Año (opcional)" error={errors.year}>
        {(control) => (
          <Input
            {...control}
            value={draft.year}
            inputMode="numeric"
            maxLength={4}
            onChange={(event) =>
              onChange({ ...draft, year: event.target.value.replace(/\D/g, '') })
            }
            className="tabular-nums"
          />
        )}
      </Field>
      <Field label="Se mide en" hint={unitLocked && 'Ya tiene registros: no se puede cambiar.'}>
        {({ id }) => (
          <Select
            id={id}
            disabled={unitLocked}
            value={draft.distanceUnit}
            options={options(DISTANCE_UNIT_LABEL)}
            onValueChange={(distanceUnit) => onChange({ ...draft, distanceUnit })}
          />
        )}
      </Field>
      {children}
    </div>
  )
}

type TextKey = 'name' | 'chassis' | 'vin' | 'ownerName' | 'notes'

/** El resto de la ficha, plegado mientras nadie lo necesite. */
export function VehicleMoreFields({
  draft,
  onChange,
  errors,
  startOpen = false,
}: VehicleFieldsProps & { startOpen?: boolean }) {
  const [toggled, setToggled] = useState(startOpen)
  const open = toggled || Boolean(errors.speedLimit || errors.customFields)
  const { details, fuelKinds } = draft
  const [fuel = 'liquid', secondFuel] = fuelKinds
  const change = (part: Partial<VehicleDetails>) =>
    onChange({ ...draft, details: { ...details, ...part } })
  /** Los dos tanques no pueden ser del mismo combustible. */
  const otherFuels = options(FUEL_KIND_LABEL).filter(({ value }) => value !== fuel)
  const setFuel = (next: FuelKind) => {
    const spare = options(FUEL_KIND_LABEL).find(({ value }) => value !== next)?.value
    const second = secondFuel === next ? spare : secondFuel
    onChange({ ...draft, fuelKinds: second ? [next, second] : [next] })
  }

  const text = (key: TextKey, label: string, maxLength: number, className?: string) => (
    <Field label={label} className={className}>
      {(control) => (
        <Input
          {...control}
          value={details[key]}
          maxLength={maxLength}
          autoComplete="off"
          onChange={(event) => change({ [key]: event.target.value })}
        />
      )}
    </Field>
  )
  const capacity = (key: 'tankCapacity' | 'secondTankCapacity', label: string) => (
    <Field label={label}>
      {(control) => (
        <DecimalInput
          {...control}
          value={details[key]}
          onChange={(value) => change({ [key]: value })}
        />
      )}
    </Field>
  )
  const price = (key: 'purchasePrice' | 'salePrice', label: string) => (
    <Field label={label}>
      {(control) => (
        <MoneyInput
          {...control}
          value={details[key]}
          onChange={(value) => change({ [key]: value })}
        />
      )}
    </Field>
  )
  const changeField = (at: number, part: Partial<VehicleDetails['customFields'][number]>) =>
    change({ customFields: details.customFields.map((f, i) => (i === at ? { ...f, ...part } : f)) })

  return (
    <div className="rounded-xl border border-line">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setToggled(!open)}
        className="flex min-h-11 w-full items-center justify-between rounded-xl px-4 text-sm font-medium text-ink"
      >
        Más datos del vehículo
        <ChevronDown
          aria-hidden="true"
          className={cn('size-4 text-ink-secondary transition-transform', open && 'rotate-180')}
        />
      </button>
      {open && (
        <div className="grid grid-cols-2 gap-3 px-4 pb-4 pt-1">
          {text('name', 'Apodo', 80, 'col-span-2')}
          <Field label="Combustible">
            {({ id }) => (
              <Select
                id={id}
                value={fuel}
                options={options(FUEL_KIND_LABEL)}
                onValueChange={setFuel}
              />
            )}
          </Field>
          {capacity('tankCapacity', 'Capacidad del tanque')}
          <div className="col-span-2">
            <Checkbox
              checked={secondFuel !== undefined}
              onChange={(checked) => {
                const next = fuel === 'lpg' ? 'liquid' : 'lpg'
                onChange({ ...draft, fuelKinds: checked ? [fuel, next] : [fuel] })
              }}
            >
              Tiene un segundo tanque
            </Checkbox>
          </div>
          {secondFuel && (
            <>
              <Field label="Segundo combustible">
                {({ id }) => (
                  <Select
                    id={id}
                    value={secondFuel}
                    options={otherFuels}
                    onValueChange={(next) => onChange({ ...draft, fuelKinds: [fuel, next] })}
                  />
                )}
              </Field>
              {capacity('secondTankCapacity', 'Capacidad del segundo')}
            </>
          )}
          <Field label="El vehículo es">
            {({ id }) => (
              <Select
                id={id}
                value={details.ownership}
                options={options(OWNERSHIP_LABEL)}
                onValueChange={(ownership) => change({ ownership })}
              />
            )}
          </Field>
          {text('ownerName', 'Propietario o entidad', 120)}
          {price('purchasePrice', 'Precio de compra')}
          {price('salePrice', 'Precio de venta')}
          {text('chassis', 'Número de chasis', 120)}
          {text('vin', 'VIN', 40)}
          <Field label="Límite de velocidad" error={errors.speedLimit}>
            {(control) => (
              <NumberInput
                {...control}
                unit="distance"
                suffix={draft.distanceUnit === 'mi' ? 'mi/h' : 'km/h'}
                className="pr-14"
                value={details.speedLimit}
                onChange={(speedLimit) => change({ speedLimit })}
              />
            )}
          </Field>
          <fieldset className="col-span-2 space-y-2">
            <legend className="mb-1.5 text-xs font-medium text-ink-secondary">
              Datos propios: póliza, GPS…
            </legend>
            {details.customFields.map((field, i) => (
              <div key={i} className="flex items-center gap-2">
                <Input
                  aria-label={`Nombre del dato ${i + 1}`}
                  aria-invalid={Boolean(errors.customFields) && !field.label.trim()}
                  placeholder="Nombre"
                  value={field.label}
                  maxLength={120}
                  onChange={(event) => changeField(i, { label: event.target.value })}
                />
                <Input
                  aria-label={`Valor del dato ${i + 1}`}
                  placeholder="Valor"
                  value={field.value}
                  maxLength={500}
                  onChange={(event) => changeField(i, { value: event.target.value })}
                />
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={`Quitar el dato ${i + 1}`}
                  onClick={() =>
                    change({ customFields: details.customFields.filter((_, other) => other !== i) })
                  }
                >
                  <Trash2 />
                </Button>
              </div>
            ))}
            {errors.customFields && (
              <p role="alert" className="text-xs text-danger">
                {errors.customFields}
              </p>
            )}
            <Button
              variant="ghost"
              size="sm"
              className="-ml-3 text-cyan hover:text-cyan"
              onClick={() =>
                change({ customFields: [...details.customFields, { label: '', value: '' }] })
              }
            >
              <Plus /> Agregar dato
            </Button>
          </fieldset>
          {text('notes', 'Notas', 2000, 'col-span-2')}
        </div>
      )}
    </div>
  )
}
