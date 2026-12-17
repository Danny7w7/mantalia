import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { EmptyState } from '@/components/fleet/empty-state'
import {
  buildTerms,
  ContractFields,
  contractErrors,
  newContractDraft,
} from '@/components/forms/contract-fields'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { NumberInput } from '@/components/forms/number-input'
import { VehiclePicker } from '@/components/forms/vehicle-picker'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { formatDate } from '@/lib/dates'
import { summarizeFinance } from '@/lib/finance'
import { formatMoney } from '@/lib/format'
import { newId } from '@/lib/id'
import { newDriver } from '@/lib/person'
import { useFleet } from '@/store/fleet-store'
import type { Contract, PaymentRecord } from '@/types/fleet'

const NEW = 'new'

/** Le entrega un vehículo disponible a un conductor, con su tarifa. */
export function ContractForm({ vehicleId, onDone }: { vehicleId?: string; onDone: () => void }) {
  const { data, units, today, dispatch } = useFleet()
  const available = units.filter((u) => !u.contract)
  const busy = new Set(units.map((u) => u.contract?.driverId))
  const free = data.drivers.filter((d) => !busy.has(d.id))

  const only = available.length === 1 ? available[0]?.vehicle.id : undefined
  const [selectedId, setSelectedId] = useState(vehicleId ?? only ?? null)
  const unit = available.find((u) => u.vehicle.id === selectedId)
  const [driverId, setDriverId] = useState(unit?.vehicle.driverId ?? NEW)
  const [name, setName] = useState('')
  const [phone, setPhone] = useState('')
  const [draft, setDraft] = useState(() => newContractDraft(today))
  const [depositTarget, setDepositTarget] = useState<number | null>(null)
  const [deposit, setDeposit] = useState<number | null>(null)
  const [submitted, setSubmitted] = useState(false)

  const previousEnd = unit?.closed[0]?.contract.closedOn ?? null
  const terms = contractErrors(draft)
  const errors = {
    ...terms,
    vehicle: !unit && 'Elige el vehículo',
    name: driverId === NEW && !name.trim() && 'Escribe el nombre',
    startsOn:
      terms.startsOn ||
      (previousEnd !== null &&
        draft.startsOn <= previousEnd &&
        `El contrato anterior cobró hasta el ${formatDate(previousEnd)}`),
  }
  const valid = !Object.values(errors).some(Boolean)
  const shown: Partial<typeof errors> = submitted ? errors : {}
  const owed =
    valid && draft.startsOn < today ? summarizeFinance(buildTerms(draft), [], today).balance : 0

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (!valid || !unit) return
    const driver =
      driverId === NEW ? newDriver(name, phone) : data.drivers.find((d) => d.id === driverId)
    if (!driver) return
    const contract: Contract = {
      ...buildTerms(draft),
      depositTarget: depositTarget && depositTarget > 0 ? depositTarget : null,
      id: newId(),
      vehicleId: unit.vehicle.id,
      driverId: driver.id,
    }
    const depositPayment: PaymentRecord | null = deposit
      ? {
          id: newId(),
          vehicleId: contract.vehicleId,
          contractId: contract.id,
          driverId: driver.id,
          amount: deposit,
          paidOn: contract.startsOn < today ? contract.startsOn : today,
          method: null,
          reference: null,
          isDeposit: true,
        }
      : null
    if (driverId === NEW) dispatch({ type: 'driver/saved', driver })
    dispatch({ type: 'contract/started', contract, deposit: depositPayment })
    toast.success(`${driver.name} quedó con ${unit.vehicle.plate}`, {
      description: `Primera cuota: ${formatDate(contract.startsOn)}`,
    })
    onDone()
  }

  if (available.length === 0) {
    return (
      <EmptyState
        title="Todos los vehículos tienen contrato"
        description="Para cambiar de conductor, primero cierra el contrato actual en la ficha del vehículo."
      />
    )
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        <Field label="Vehículo" error={shown.vehicle}>
          {(control) => (
            <VehiclePicker
              {...control}
              units={available}
              value={selectedId}
              onChange={setSelectedId}
            />
          )}
        </Field>
        <div className="grid grid-cols-2 gap-3">
          {free.length > 0 && (
            <Field label="Conductor" className="col-span-2">
              {({ id }) => (
                <Select
                  id={id}
                  value={driverId}
                  onValueChange={setDriverId}
                  options={[
                    { value: NEW, label: 'Nuevo conductor' },
                    ...free.map((d) => ({ value: d.id, label: d.name })),
                  ]}
                />
              )}
            </Field>
          )}
          {driverId === NEW && (
            <>
              <Field label="Nombre" error={shown.name}>
                {(control) => (
                  <Input
                    {...control}
                    data-autofocus
                    value={name}
                    maxLength={80}
                    autoComplete="off"
                    onChange={(event) => setName(event.target.value)}
                  />
                )}
              </Field>
              <Field label="Teléfono (opcional)">
                {(control) => (
                  <Input
                    {...control}
                    type="tel"
                    value={phone}
                    maxLength={30}
                    autoComplete="off"
                    onChange={(event) => setPhone(event.target.value)}
                    className="tabular-nums"
                  />
                )}
              </Field>
            </>
          )}
        </div>
        <ContractFields draft={draft} onChange={setDraft} errors={shown} />
        <div className="space-y-1.5">
          <div className="grid grid-cols-2 gap-3">
            <Field label="Depósito acordado (opcional)">
              {(control) => (
                <NumberInput
                  {...control}
                  unit="money"
                  value={depositTarget}
                  onChange={setDepositTarget}
                />
              )}
            </Field>
            <Field label="Abono inicial (opcional)">
              {(control) => (
                <NumberInput {...control} unit="money" value={deposit} onChange={setDeposit} />
              )}
            </Field>
          </div>
          <p className="text-xs text-ink-secondary">
            Garantía reembolsable: se descuenta de la deuda al cerrar. Puedes registrar más abonos
            después.
          </p>
        </div>
      </div>
      <FormFooter submit="Asignar conductor">
        {owed > 0 && (
          <p className="text-xs tabular-nums text-ink-secondary">
            Con ese inicio ya debe <span className="text-ink">{formatMoney(owed)}</span> en cuotas.
          </p>
        )}
      </FormFooter>
    </form>
  )
}
