import { FileText, Plus } from 'lucide-react'
import { CurrencyText } from '@/components/fleet/currency-text'
import { EmptyState } from '@/components/fleet/empty-state'
import { DocumentPill } from '@/components/fleet/document-pill'
import { Button } from '@/components/ui/button'
import { DOCUMENTS } from '@/lib/catalog'
import { formatDate } from '@/lib/dates'
import type { FleetUnit } from '@/lib/fleet'
import { useUi } from '@/store/ui-store'

export function DocumentsTab({ unit }: { unit: FleetUnit }) {
  const { openModal } = useUi()
  const { vehicle, documents } = unit
  return (
    <div className="space-y-5">
      <Button
        variant="primary"
        className="h-10 w-full"
        onClick={() => openModal({ kind: 'document', vehicleId: vehicle.id })}
      >
        <Plus /> Registrar documento
      </Button>
      {documents.length === 0 ? (
        <EmptyState
          icon={FileText}
          title="Sin documentos registrados"
          description="Registra el SOAT y la tecnomecánica para recibir las alertas a tiempo."
        />
      ) : (
        <ul className="space-y-3">
          {documents.map(({ document, tone, daysLeft }) => (
            <li key={document.id} className="rounded-xl border border-line p-4">
              <div className="flex items-start justify-between gap-3">
                <div className="min-w-0">
                  <p className="text-sm font-medium text-ink">{DOCUMENTS[document.type].label}</p>
                  <p className="mt-0.5 truncate text-xs text-ink-secondary">
                    {document.number ? (
                      <span className="font-mono tabular-nums">{document.number}</span>
                    ) : (
                      'Sin número'
                    )}
                    {document.issuer && ` · ${document.issuer}`}
                  </p>
                </div>
                <DocumentPill tone={tone} daysLeft={daysLeft} />
              </div>
              <div className="mt-3 flex items-end justify-between gap-3">
                <p className="text-xs tabular-nums text-ink-secondary">
                  {formatDate(document.issuedOn)} –{' '}
                  <span className="text-ink">{formatDate(document.expiresOn)}</span>
                  <br />
                  <CurrencyText value={document.cost} />
                  {document.estimated && ' · Vencimiento estimado desde la fecha de pago'}
                </p>
                {tone !== 'active' && (
                  <Button
                    size="sm"
                    onClick={() =>
                      openModal({
                        kind: 'document',
                        vehicleId: vehicle.id,
                        documentType: document.type,
                      })
                    }
                  >
                    Renovar
                  </Button>
                )}
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
