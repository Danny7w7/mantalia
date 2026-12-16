import { Pencil } from 'lucide-react'
import { DetailList } from '@/components/drawer/detail-list'
import { CurrencyText } from '@/components/fleet/currency-text'
import { FilesField } from '@/components/forms/files-field'
import { Button } from '@/components/ui/button'
import { incomeTypeLabel, paymentMethodLabel } from '@/lib/catalog'
import { formatDate } from '@/lib/dates'
import { vehicleName } from '@/lib/fleet'
import { formatDistance } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'

/** Un pago recibido, con sus comprobantes. */
export function PaymentDetail({ paymentId }: { paymentId: string }) {
  const { data, attach } = useFleet()
  const { openModal } = useUi()
  const payment = data.payments.find((p) => p.id === paymentId)
  const vehicle = data.vehicles.find((v) => v.id === payment?.vehicleId)
  if (!payment || !vehicle) return null
  const driver = data.drivers.find((d) => d.id === payment.driverId)
  const type = incomeTypeLabel(payment)
  const { installments } = payment
  return (
    <>
      <div className="space-y-5 p-5">
        <DetailList
          items={[
            ['Valor', <CurrencyText value={payment.amount} mono className="font-semibold" />],
            ...(type ? [['Tipo', type] as [string, string]] : []),
            ...(installments ? [['Cuotas', String(installments.count)] as [string, string]] : []),
            ['Vehículo', `${vehicle.plate} · ${vehicleName(vehicle)}`],
            ['Fecha', formatDate(payment.paidOn)],
            ['Conductor', driver?.name ?? 'Sin registrar'],
            ['Medio de pago', paymentMethodLabel(payment) || 'Sin registrar'],
            ['Referencia', payment.reference ?? 'Sin registrar'],
            [
              'Odómetro',
              payment.odometer
                ? formatDistance(payment.odometer, vehicle.distanceUnit)
                : 'Sin registrar',
            ],
          ]}
        />
        {payment.note && <p className="text-sm text-ink">{payment.note}</p>}
        <FilesField entryIds={[paymentId]} onAdd={(files) => attach(paymentId, files)} />
        {/* Un flete es de una ruta vieja: ya no se corrige. */}
        {payment.freight && (
          <Button
            variant="ghost"
            size="sm"
            className="-ml-3 text-cyan hover:text-cyan"
            onClick={() => openModal({ kind: 'entry', entryId: paymentId })}
          >
            Ver la ruta
          </Button>
        )}
      </div>
      {!payment.freight && (
        <div className="sticky bottom-0 border-t border-line bg-surface px-5 py-4">
          <Button
            variant="primary"
            className="h-11 w-full sm:h-10"
            onClick={() =>
              openModal({ kind: 'income', vehicleId: vehicle.id, incomeId: paymentId })
            }
          >
            <Pencil /> Editar
          </Button>
        </div>
      )}
    </>
  )
}
