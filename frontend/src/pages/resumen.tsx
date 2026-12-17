import { KpiStrip } from '@/components/dashboard/kpi-strip'
import { Onboarding } from '@/components/dashboard/onboarding'
import { OperationsRadar } from '@/components/dashboard/operations-radar'
import { UnitsTable } from '@/components/dashboard/units-table'
import { buildRadar, fleetKpis } from '@/lib/fleet'
import { useFleet } from '@/store/fleet-store'

export function Resumen() {
  const { units, today } = useFleet()
  const kpis = fleetKpis(units, today, { includeClosed: false })
  return (
    <div className="space-y-5">
      <Onboarding />
      <KpiStrip kpis={kpis} />
      <div className="grid grid-cols-1 items-start gap-5 lg:grid-cols-12">
        <div className="min-w-0 lg:col-span-8">
          <UnitsTable units={units} />
        </div>
        <div className="min-w-0 lg:col-span-4">
          <OperationsRadar radar={buildRadar(units)} showCharges={kpis.contracts > 0} />
        </div>
      </div>
    </div>
  )
}
