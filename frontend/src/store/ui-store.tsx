import { createContext, use, useMemo, useState, type ReactNode } from 'react'
import type { DocumentType, ISODate } from '@/types/fleet'

export type DrawerTab = 'finance' | 'maintenance' | 'documents'

export type ModalState =
  /** Sin `contractId`, el pago va al contrato abierto. */
  | { kind: 'payment'; vehicleId?: string; contractId?: string }
  /** Otro ingreso que no es una cuota. Con `incomeId` se corrige cualquiera. */
  | { kind: 'income'; vehicleId?: string; incomeId?: string }
  /** Un pago ya registrado, con sus archivos. */
  | { kind: 'payment-detail'; paymentId: string }
  /** `service` es la clave que da `serviceKey`. */
  | { kind: 'maintenance'; vehicleId?: string; service?: string }
  /** Detalle de una visita de `serviceVisits`. */
  | { kind: 'visit'; vehicleId: string; visitId: string }
  | { kind: 'visit-edit'; vehicleId: string; visitId: string }
  /** Con `planId` se edita uno que ya existe. */
  | { kind: 'plan'; vehicleId?: string; planId?: string }
  | { kind: 'document'; vehicleId?: string; documentType?: DocumentType }
  /** Con `expenseId` se corrige uno que ya existe. */
  | { kind: 'expense'; vehicleId?: string; expenseId?: string; expenseType?: string }
  /** Con `refuelId` se corrige uno que ya existe. */
  | { kind: 'refuel'; vehicleId?: string; refuelId?: string }
  | { kind: 'reading'; vehicleId?: string }
  /** Con `tripId` se corrige una que ya existe. */
  | { kind: 'trip'; vehicleId?: string; tripId?: string }
  /** Detalle de cualquier registro: también los que el panel no trae con la flota. */
  | { kind: 'entry'; entryId: string }
  /** Crear otra cuenta. */
  | { kind: 'account' }
  /** Con `vehicleId` se edita uno que ya existe, activo o no. */
  | { kind: 'vehicle'; vehicleId?: string }
  /** La ficha de una persona. `access` la abre con la parte de acceso a la vista. */
  | { kind: 'person'; personId?: string; access?: boolean }
  | { kind: 'profile'; profileId?: string }
  /** Un elemento de una lista de la cuenta. */
  | { kind: 'list-item'; list: string; itemId?: string }
  /** Llenar un checklist. Con `checklistId` se corrige uno. */
  | { kind: 'checklist'; vehicleId?: string; checklistId?: string }
  | { kind: 'checklist-detail'; checklistId: string }
  /** El formulario con sus preguntas. Con `formId` se edita uno. */
  | { kind: 'checklist-form'; formId?: string }
  | { kind: 'contract'; vehicleId?: string }
  | { kind: 'contract-close'; vehicleId: string }
  | { kind: 'rate'; vehicleId: string }
  | { kind: 'day-rate'; vehicleId?: string; date?: ISODate }
  /** Con `chargeId` se corrige o elimina uno que ya existe. Funciona en contratos abiertos o cerrados. */
  | { kind: 'extra-charge'; contractId: string; chargeId?: string }
  /** Define o ajusta el depósito acordado en un contrato. */
  | { kind: 'deposit-target'; contractId: string }

interface UiStore {
  /** Texto del buscador global: filtra la vista actual por placa o conductor. */
  query: string
  setQuery: (query: string) => void
  drawer: { vehicleId: string; tab: DrawerTab } | null
  openDrawer: (vehicleId: string, tab?: DrawerTab) => void
  closeDrawer: () => void
  modal: ModalState | null
  openModal: (modal: ModalState) => void
  closeModal: () => void
}

const UiContext = createContext<UiStore | null>(null)

export function UiProvider({ children }: { children: ReactNode }) {
  const [query, setQuery] = useState('')
  const [drawer, setDrawer] = useState<UiStore['drawer']>(null)
  const [modal, setModal] = useState<ModalState | null>(null)

  const value = useMemo<UiStore>(
    () => ({
      query,
      setQuery,
      drawer,
      openDrawer: (vehicleId, tab = 'finance') => setDrawer({ vehicleId, tab }),
      closeDrawer: () => setDrawer(null),
      modal,
      openModal: setModal,
      closeModal: () => setModal(null),
    }),
    [query, drawer, modal],
  )

  return <UiContext value={value}>{children}</UiContext>
}

export function useUi(): UiStore {
  const store = use(UiContext)
  if (!store) throw new Error('useUi debe usarse dentro de <UiProvider>')
  return store
}
