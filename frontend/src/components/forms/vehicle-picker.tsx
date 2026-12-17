import { Command } from 'cmdk'
import { ChevronsUpDown } from 'lucide-react'
import { useState } from 'react'
import { PlateBadge } from '@/components/fleet/plate-badge'
import { FinancePill } from '@/components/fleet/unit-cells'
import { fieldClass } from '@/components/ui/input'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { unitMatchesQuery, vehicleName, type FleetUnit } from '@/lib/fleet'
import { cn } from '@/lib/utils'

interface VehiclePickerProps {
  id?: string
  units: FleetUnit[]
  value: string | null
  onChange: (vehicleId: string) => void
  'data-autofocus'?: true
  'aria-invalid'?: boolean
  'aria-describedby'?: string
}

/** Elegir vehículo escribiendo la placa o el nombre del conductor. */
export function VehiclePicker({ units, value, onChange, ...props }: VehiclePickerProps) {
  const [open, setOpen] = useState(false)
  const [search, setSearch] = useState('')
  const selected = units.find((u) => u.vehicle.id === value)
  const matches = units.filter((unit) => unitMatchesQuery(unit, search))

  return (
    // `modal` permite desplazar la lista dentro del diálogo.
    <Popover
      modal
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        setSearch('')
      }}
    >
      <PopoverTrigger asChild>
        <button
          type="button"
          className={cn(fieldClass, 'flex h-12 items-center justify-between gap-3 text-left')}
          {...props}
        >
          {selected ? (
            <span className="flex min-w-0 items-center gap-3">
              <PlateBadge plate={selected.vehicle.plate} color={selected.vehicle.color} />
              <span className="min-w-0 leading-tight">
                <span className="block truncate text-sm">
                  {selected.driver?.name ?? 'Sin conductor'}
                </span>
                <span className="block truncate text-xs text-ink-secondary">
                  {vehicleName(selected.vehicle)}
                </span>
              </span>
            </span>
          ) : (
            <span className="text-ink-muted">Elegir vehículo</span>
          )}
          <ChevronsUpDown className="size-4 shrink-0 text-ink-secondary" aria-hidden="true" />
        </button>
      </PopoverTrigger>
      <PopoverContent>
        <Command shouldFilter={false} label="Buscar vehículo">
          <Command.Input
            value={search}
            onValueChange={setSearch}
            placeholder="Placa o conductor"
            className="h-10 w-full border-b border-line-strong bg-transparent px-3 text-sm text-ink outline-none"
          />
          <Command.List className="scrollbar-slim max-h-64 overflow-y-auto p-1">
            {matches.length === 0 && (
              <p className="px-3 py-6 text-center text-xs text-ink-secondary">Sin resultados</p>
            )}
            {matches.map((unit) => (
              <Command.Item
                key={unit.vehicle.id}
                value={unit.vehicle.id}
                onSelect={() => {
                  onChange(unit.vehicle.id)
                  setOpen(false)
                }}
                className="flex h-11 cursor-pointer items-center gap-3 rounded-md px-2 text-sm text-ink data-[selected=true]:bg-line"
              >
                <PlateBadge plate={unit.vehicle.plate} color={unit.vehicle.color} size="sm" />
                <span className="min-w-0 flex-1 truncate">
                  {unit.driver?.name ?? <span className="text-ink-secondary">Sin conductor</span>}
                </span>
                {unit.finance?.status === 'overdue' && <FinancePill unit={unit} />}
              </Command.Item>
            ))}
          </Command.List>
        </Command>
      </PopoverContent>
    </Popover>
  )
}
