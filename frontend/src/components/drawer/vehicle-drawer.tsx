import { Pencil } from 'lucide-react'
import { DocumentsTab } from '@/components/drawer/documents-tab'
import { FinanceTab } from '@/components/drawer/finance-tab'
import { MaintenanceTab } from '@/components/drawer/maintenance-tab'
import { PlateBadge } from '@/components/fleet/plate-badge'
import { StatusPill } from '@/components/fleet/status-pill'
import { toneFill } from '@/components/fleet/tone'
import { Button } from '@/components/ui/button'
import { DialogCloseButton } from '@/components/ui/dialog'
import { Sheet, SheetContent, SheetDescription, SheetTitle } from '@/components/ui/sheet'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { useLast } from '@/hooks/use-last'
import { OPERATIONAL_STATUS, VEHICLE_TYPE_LABEL } from '@/lib/catalog'
import { overdueAccounts, vehicleName, type FleetUnit } from '@/lib/fleet'
import { formatDistance } from '@/lib/format'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'
import { useUi, type DrawerTab } from '@/store/ui-store'
import type { StatusTone } from '@/types/fleet'

const worstTone = (items: { tone: StatusTone }[]): StatusTone =>
  (['danger', 'warning'] as const).find((tone) => items.some((i) => i.tone === tone)) ?? 'active'

function tabTones(unit: FleetUnit): Record<DrawerTab, StatusTone> {
  return {
    finance: overdueAccounts([unit]).length > 0 ? 'danger' : 'active',
    maintenance: worstTone(unit.plans),
    documents: worstTone(unit.documents),
  }
}

const TABS: { value: DrawerTab; label: string }[] = [
  { value: 'finance', label: 'Finanzas' },
  { value: 'maintenance', label: 'Mantenimiento' },
  { value: 'documents', label: 'Documentos' },
]

export function VehicleDrawer() {
  const { units } = useFleet()
  const { drawer, openDrawer, closeDrawer } = useUi()
  const shown = useLast(drawer)
  const unit = units.find((u) => u.vehicle.id === shown?.vehicleId)

  return (
    <Sheet open={drawer !== null} onOpenChange={(open) => !open && closeDrawer()}>
      {shown && unit && (
        <SheetContent side="right" className="w-full sm:w-[540px]">
          <DrawerHeader unit={unit} />
          <Tabs
            value={shown.tab}
            onValueChange={(tab) => openDrawer(unit.vehicle.id, tab as DrawerTab)}
            className="flex min-h-0 flex-1 flex-col"
          >
            <TabsList className="shrink-0 px-2">
              {TABS.map(({ value, label }) => {
                const tone = tabTones(unit)[value]
                return (
                  <TabsTrigger key={value} value={value}>
                    {label}
                    {tone !== 'active' && (
                      <span className={cn('size-1.5 rounded-full', toneFill[tone])}>
                        <span className="sr-only">con pendientes</span>
                      </span>
                    )}
                  </TabsTrigger>
                )
              })}
            </TabsList>
            <div className="scrollbar-slim min-h-0 flex-1 overflow-y-auto p-5">
              <TabsContent value="finance">
                <FinanceTab unit={unit} />
              </TabsContent>
              <TabsContent value="maintenance">
                <MaintenanceTab unit={unit} />
              </TabsContent>
              <TabsContent value="documents">
                <DocumentsTab unit={unit} />
              </TabsContent>
            </div>
          </Tabs>
        </SheetContent>
      )}
    </Sheet>
  )
}

function DrawerHeader({ unit }: { unit: FleetUnit }) {
  const { openModal } = useUi()
  const { vehicle, driver } = unit
  const status = OPERATIONAL_STATUS[vehicle.status]
  return (
    <header className="shrink-0 px-5 pb-4 pt-5">
      <div className="flex items-center gap-3">
        <SheetTitle asChild>
          <h2>
            <PlateBadge plate={vehicle.plate} color={vehicle.color} size="lg" />
          </h2>
        </SheetTitle>
        <StatusPill tone={status.tone}>{status.label}</StatusPill>
        <div className="-mr-2 ml-auto flex">
          {vehicle.details && (
            <Button
              variant="ghost"
              size="icon"
              aria-label="Editar el vehículo"
              title="Editar el vehículo"
              onClick={() => openModal({ kind: 'vehicle', vehicleId: vehicle.id })}
            >
              <Pencil />
            </Button>
          )}
          <DialogCloseButton />
        </div>
      </div>
      <SheetDescription className="mt-3 text-sm text-ink">
        {vehicleName(vehicle)} <span className="tabular-nums">{vehicle.year}</span>
        <span className="text-ink-secondary"> · {VEHICLE_TYPE_LABEL[vehicle.type]}</span>
      </SheetDescription>
      <p className="mt-1 text-xs tabular-nums text-ink-secondary">
        {driver ? (
          <>
            {driver.name}
            {driver.phone && (
              <>
                {' · '}
                <a
                  href={`tel:${driver.phone.replace(/\s/g, '')}`}
                  className="text-cyan underline-offset-4 hover:underline"
                >
                  {driver.phone}
                </a>
              </>
            )}
          </>
        ) : (
          'Sin conductor asignado'
        )}
        {' · '}
        <button
          type="button"
          aria-label={`Actualizar odómetro: ${formatDistance(vehicle.odometer, vehicle.distanceUnit)}`}
          className="rounded text-cyan underline-offset-4 hover:underline"
          onClick={() => openModal({ kind: 'reading', vehicleId: vehicle.id })}
        >
          {formatDistance(vehicle.odometer, vehicle.distanceUnit)}
        </button>
      </p>
    </header>
  )
}
