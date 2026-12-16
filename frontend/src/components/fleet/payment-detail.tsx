import { DetailList } from '@/components/drawer/detail-list'
import { CurrencyText } from '@/components/fleet/currency-text'
import { FilesField } from '@/components/forms/files-field'
import { PAYMENT_METHOD_LABEL } from '@/lib/catalog'
import { formatDate } from '@/lib/dates'
import { vehicleName } from '@/lib/fleet'
import { formatDistance } from '@/lib/format'
import { useFleet } from '@/store/fleet-store'

/** Un pago recibido, con sus comprobantes. */
export function PaymentDetail({ paymentId }: { paymentId: string }) {
  const { data, attach } = useFleet()
  const payment = data.payments.find((p) => p.id === paymentId)
  const vehicle = data.vehicles.find((v) => v.id === payment?.vehicleId)
  if (!payment || !vehicle) return null
  const driver = data.drivers.find((d) => d.id === payment.driverId)
  return (
    <div className="space-y-5 p-5">
      <DetailList
        items={[
          ['Valor', <CurrencyText value={payment.amount} mono className="font-semibold" />],
          ['Vehículo', `${vehicle.plate} · ${vehicleName(vehicle)}`],
          ['Fecha', formatDate(payment.paidOn)],
          ['Conductor', driver?.name ?? 'Sin registrar'],
          [
            'Medio de pago',
            payment.method ? PAYMENT_METHOD_LABEL[payment.method] : 'Sin registrar',
          ],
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
      {/* Ahí se corrige o se borra. */}
      <a
        href={`/entries/${paymentId}`}
        className="inline-flex min-h-8 items-center text-xs text-cyan underline-offset-4 hover:underline"
      >
        Ver el registro completo
      </a>
    </div>
  )
}
