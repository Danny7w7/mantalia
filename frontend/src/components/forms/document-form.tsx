import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { DOCUMENTS, options } from '@/lib/catalog'
import { addMonths, formatDate, formatRelativeDays, isValidISODate } from '@/lib/dates'
import { hasMouse } from '@/lib/device'
import type { FleetUnit } from '@/lib/fleet'
import { newId } from '@/lib/id'
import { useFleet } from '@/store/fleet-store'
import type { DocumentType, ISODate } from '@/types/fleet'

const currentOf = (unit: FleetUnit | undefined, type: DocumentType) =>
  unit?.documents.find((d) => d.document.type === type)

/** Si el actual sigue vigente, el nuevo empieza a contar cuando ese termina. */
function suggestion(unit: FleetUnit | undefined, type: DocumentType, today: ISODate) {
  const current = currentOf(unit, type)
  const from = current && current.daysLeft >= 0 ? current.document.expiresOn : today
  return {
    issuer: current?.document.issuer ?? '',
    cost: current?.document.cost ?? DOCUMENTS[type].standardCost,
    expiresOn: addMonths(from, DOCUMENTS[type].validityMonths),
  }
}

interface DocumentFormProps {
  vehicleId?: string
  documentType?: DocumentType
  onDone: () => void
}

export function DocumentForm({ vehicleId, documentType, onDone }: DocumentFormProps) {
  const { units, today, dispatch } = useFleet()
  const [selectedId, setSelectedId] = useState(vehicleId ?? null)
  const unit = units.find((u) => u.vehicle.id === selectedId)
  const [type, setType] = useState<DocumentType>(
    () => documentType ?? unit?.documents[0]?.document.type ?? 'soat',
  )
  const [number, setNumber] = useState('')
  const [issuer, setIssuer] = useState(() => suggestion(unit, type, today).issuer)
  const [cost, setCost] = useState<number | null>(() => suggestion(unit, type, today).cost)
  const [issuedOn, setIssuedOn] = useState(today)
  const [expiresOn, setExpiresOn] = useState(() => suggestion(unit, type, today).expiresOn)
  const [submitted, setSubmitted] = useState(false)

  const fill = (nextUnit: FleetUnit | undefined, nextType: DocumentType) => {
    const suggested = suggestion(nextUnit, nextType, today)
    setIssuer(suggested.issuer)
    setCost(suggested.cost)
    setExpiresOn(suggested.expiresOn)
  }

  const current = currentOf(unit, type)
  const errors = {
    vehicle: !unit && 'Elige el vehículo',
    number: !number.trim() && 'Escribe el número del documento',
    cost: cost === null && 'Escribe el costo, o 0 si no tuvo',
    issuedOn:
      (!isValidISODate(issuedOn) && 'Elige una fecha') ||
      (issuedOn > today && 'La fecha no puede ser futura'),
    expiresOn:
      (!isValidISODate(expiresOn) && 'Elige una fecha') ||
      (expiresOn <= issuedOn && 'Debe vencer después de expedirse') ||
      (current !== undefined &&
        expiresOn <= current.document.expiresOn &&
        `El actual vence el ${formatDate(current.document.expiresOn)}; este debe vencer después`),
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (Object.values(errors).some(Boolean) || !unit || cost === null) return
    dispatch({
      type: 'document/added',
      document: {
        id: newId(),
        vehicleId: unit.vehicle.id,
        type,
        number: number.trim(),
        issuer: issuer.trim(),
        issuedOn,
        expiresOn,
        cost,
      },
    })
    toast.success(`${DOCUMENTS[type].label}: documento registrado`, {
      description: `${unit.vehicle.plate} · Vence el ${formatDate(expiresOn)}`,
    })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        <Field label="Vehículo" error={submitted && errors.vehicle}>
          {(control) => (
            <VehiclePicker
              {...control}
              units={units}
              data-autofocus={!vehicleId || undefined}
              value={selectedId}
              onChange={(id) => {
                setSelectedId(id)
                fill(
                  units.find((u) => u.vehicle.id === id),
                  type,
                )
              }}
            />
          )}
        </Field>
        <Field
          label="Documento"
          hint={
            current &&
            `El actual ${current.daysLeft < 0 ? 'venció' : 'vence'} ${formatRelativeDays(current.daysLeft)} (${formatDate(current.document.expiresOn)})`
          }
        >
          {({ id }) => (
            <Select
              id={id}
              value={type}
              options={options(DOCUMENTS)}
              onValueChange={(next) => {
                setType(next)
                fill(unit, next)
              }}
            />
          )}
        </Field>
        <div className="grid grid-cols-2 gap-3">
          <Field label="Número" error={submitted && errors.number}>
            {(control) => (
              <Input
                {...control}
                value={number}
                data-autofocus={(vehicleId && hasMouse()) || undefined}
                maxLength={40}
                autoComplete="off"
                onChange={(event) => setNumber(event.target.value)}
                className="font-mono tabular-nums"
              />
            )}
          </Field>
          <Field label="Entidad (opcional)">
            {(control) => (
              <Input
                {...control}
                value={issuer}
                maxLength={80}
                onChange={(event) => setIssuer(event.target.value)}
              />
            )}
          </Field>
          <Field label="Fecha de expedición" error={submitted && errors.issuedOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={issuedOn}
                max={today}
                onChange={(event) => setIssuedOn(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
          <Field label="Vence" error={submitted && errors.expiresOn}>
            {(control) => (
              <Input
                {...control}
                type="date"
                value={expiresOn}
                min={issuedOn}
                onChange={(event) => setExpiresOn(event.target.value)}
                className="tabular-nums"
              />
            )}
          </Field>
        </div>
        <Field label="Costo" error={submitted && errors.cost}>
          {(control) => <NumberInput {...control} unit="money" value={cost} onChange={setCost} />}
        </Field>
      </div>
      <FormFooter submit="Guardar documento" />
    </form>
  )
}
