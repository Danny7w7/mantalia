import { BellRing, CarFront, HandCoins, TrendingDown } from 'lucide-react'
import { useState } from 'react'
import { CurrencyText } from '@/components/fleet/currency-text'
import { KpiCard } from '@/components/fleet/kpi-card'
import { Meter } from '@/components/fleet/meter'
import { SegmentedControl } from '@/components/fleet/segmented-control'
import { toneFill } from '@/components/fleet/tone'
import { account } from '@/lib/account'
import { OPERATIONAL_STATUS } from '@/lib/catalog'
import type { Collection, FleetKpis } from '@/lib/fleet'
import { formatNumber, formatPercent, plural } from '@/lib/format'
import { cn } from '@/lib/utils'
import type { OperationalStatus } from '@/types/fleet'

/** Cuánto de lo esperado está cubierto. Sin cuotas no hay con qué comparar. */
export function Compliance({ collection }: { collection: Collection }) {
  const { expected, compliance } = collection
  if (expected === 0) return <p>Sin cuotas definidas para este periodo</p>
  return (
    <>
      <Meter value={compliance} label="Cumplimiento del recaudo" className="mb-2" />
      <span className="font-medium text-ink">{formatPercent(compliance)}</span> cubierto de{' '}
      <CurrencyText value={expected} /> en cuotas
    </>
  )
}

/** Mensaje de mora en cero: buena noticia solo si hay cuotas que vigilar. */
export function NoDebt({ kpis }: { kpis: FleetKpis }) {
  if (kpis.contracts === 0) return <>Sin cuotas definidas no se puede calcular</>
  return <span className="text-active">Nadie debe cuotas anteriores</span>
}

/** La cifra de mora; sin cuotas definidas no es cero, es desconocida. */
export function DebtValue({ kpis }: { kpis: FleetKpis }) {
  if (kpis.contracts === 0) return <>—</>
  return (
    <CurrencyText value={kpis.overdueAmount} tone={kpis.overdueAmount > 0 ? 'danger' : undefined} />
  )
}

function CollectionKpi({ kpis }: { kpis: FleetKpis }) {
  const [period, setPeriod] = useState<'today' | 'month'>('today')
  const { collected } = kpis[period]
  return (
    <KpiCard
      label={period === 'today' ? 'Recaudo del día' : 'Recaudo del mes'}
      icon={HandCoins}
      value={<CurrencyText value={collected} />}
      control={
        <SegmentedControl
          label="Periodo del recaudo"
          size="sm"
          value={period}
          onChange={setPeriod}
          options={[
            { value: 'today', label: 'Día' },
            { value: 'month', label: 'Mes' },
          ]}
        />
      }
    >
      <Compliance collection={kpis[period]} />
    </KpiCard>
  )
}

const STATUS_ORDER: { key: OperationalStatus; label: string }[] = [
  { key: 'active', label: 'Operativas' },
  { key: 'idle', label: 'Disponibles' },
]

function FleetStatusKpi({ kpis }: { kpis: FleetKpis }) {
  const total = STATUS_ORDER.reduce((sum, { key }) => sum + kpis.status[key], 0)
  return (
    <KpiCard
      label="Estado de flota"
      icon={CarFront}
      value={
        <>
          {formatNumber(kpis.status.active)}
          <span className="text-base font-medium text-ink-secondary"> / {formatNumber(total)}</span>
        </>
      }
    >
      <div className="mb-2 flex h-1.5 gap-0.5 overflow-hidden rounded-full" aria-hidden="true">
        {STATUS_ORDER.filter(({ key }) => kpis.status[key] > 0).map(({ key }) => (
          <span
            key={key}
            className={toneFill[OPERATIONAL_STATUS[key].tone]}
            style={{ flexGrow: kpis.status[key] }}
          />
        ))}
      </div>
      <ul className="flex flex-wrap gap-x-3 gap-y-1">
        {STATUS_ORDER.map(({ key, label }) => (
          <li key={key} className="inline-flex items-center gap-1.5">
            <span
              className={cn('size-1.5 rounded-full', toneFill[OPERATIONAL_STATUS[key].tone])}
              aria-hidden="true"
            />
            <span className="font-medium text-ink">{kpis.status[key]}</span> {label}
          </li>
        ))}
      </ul>
    </KpiCard>
  )
}

export function KpiStrip({ kpis }: { kpis: FleetKpis }) {
  const inDebt = kpis.overdueAmount > 0
  const upcoming = kpis.upcomingDocuments + kpis.upcomingMaintenance
  return (
    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
      <CollectionKpi kpis={kpis} />
      <KpiCard label="Saldo en mora" icon={TrendingDown} value={<DebtValue kpis={kpis} />}>
        {inDebt ? (
          <>
            <span className="font-medium text-ink">
              {plural(kpis.overdueDrivers, 'conductor', 'conductores')}
            </span>{' '}
            con cuotas de días anteriores sin pagar
          </>
        ) : (
          <NoDebt kpis={kpis} />
        )}
      </KpiCard>
      <FleetStatusKpi kpis={kpis} />
      <KpiCard
        label={`Alertas próximas (${account.alertWindowDays} días)`}
        icon={BellRing}
        value={formatNumber(upcoming)}
      >
        <p>
          <span className="font-medium text-ink">
            {plural(kpis.upcomingDocuments, 'documento', 'documentos')}
          </span>{' '}
          ·{' '}
          <span className="font-medium text-ink">
            {plural(kpis.upcomingMaintenance, 'mantenimiento', 'mantenimientos')}
          </span>
        </p>
        {kpis.expired > 0 ? (
          <p className="mt-1 text-danger">
            Además, {plural(kpis.expired, 'ya vencido', 'ya vencidos')}
          </p>
        ) : (
          <p className="mt-1 text-active">Nada vencido</p>
        )}
      </KpiCard>
    </div>
  )
}
