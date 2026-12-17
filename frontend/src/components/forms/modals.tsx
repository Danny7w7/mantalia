import { EntryDetail } from '@/components/fleet/entry-detail'
import { AccountForm } from '@/components/forms/account-form'
import { ChecklistDetail } from '@/components/fleet/checklist-detail'
import { SegmentedControl } from '@/components/fleet/segmented-control'
import { PaymentDetail } from '@/components/fleet/payment-detail'
import { VisitDetail } from '@/components/fleet/visit-detail'
import { ChecklistBuilder } from '@/components/forms/checklist-builder'
import { ChecklistForm } from '@/components/forms/checklist-form'
import { CloseContractForm } from '@/components/forms/close-contract-form'
import { ContractForm } from '@/components/forms/contract-form'
import { DayRateForm } from '@/components/forms/day-rate-form'
import { DepositTargetForm } from '@/components/forms/deposit-target-form'
import { DocumentForm } from '@/components/forms/document-form'
import { ExpenseForm } from '@/components/forms/expense-form'
import { ExtraChargeForm } from '@/components/forms/extra-charge-form'
import { IncomeForm } from '@/components/forms/income-form'
import { ListItemForm } from '@/components/forms/list-item-form'
import { MaintenanceForm } from '@/components/forms/maintenance-form'
import { PaymentForm } from '@/components/forms/payment-form'
import { PersonForm } from '@/components/forms/person-form'
import { PlanForm } from '@/components/forms/plan-form'
import { ProfileForm } from '@/components/forms/profile-form'
import { RateForm } from '@/components/forms/rate-form'
import { ReadingForm } from '@/components/forms/reading-form'
import { RefuelForm } from '@/components/forms/refuel-form'
import { TripForm } from '@/components/forms/trip-form'
import { VehicleEditForm } from '@/components/forms/vehicle-edit-form'
import { VehicleForm } from '@/components/forms/vehicle-form'
import { Dialog, DialogContent, DialogHeader } from '@/components/ui/dialog'
import { useLast } from '@/hooks/use-last'
import { useLinkedModal } from '@/hooks/use-linked-modal'
import { account } from '@/lib/account'
import { useUi, type ModalState } from '@/store/ui-store'

/** Los registros rápidos. Se abren desde cualquier vista con `openModal`. */
export function Modals() {
  const { modal, closeModal } = useUi()
  const shown = useLast(modal)
  useLinkedModal()
  return (
    <Dialog open={modal !== null} onOpenChange={(open) => !open && closeModal()}>
      {shown && (
        <DialogContent>
          <ModalBody modal={shown} />
        </DialogContent>
      )}
    </Dialog>
  )
}

function ModalBody({ modal }: { modal: ModalState }) {
  const { openModal, closeModal } = useUi()
  switch (modal.kind) {
    case 'payment':
      return (
        <>
          <DialogHeader
            title="Registrar pago rápido"
            description="El valor se llena con lo que el conductor tiene pendiente."
          />
          <PaymentForm
            vehicleId={modal.vehicleId}
            contractId={modal.contractId}
            onDone={closeModal}
          />
        </>
      )
    case 'income':
      return (
        <>
          <DialogHeader
            title={modal.incomeId ? 'Editar ingreso' : 'Registrar otro ingreso'}
            description={
              modal.incomeId
                ? 'Corrige el valor, la fecha o los datos de lo que se recibió.'
                : 'Lo que entra aparte de la cuota del conductor.'
            }
          />
          <IncomeForm vehicleId={modal.vehicleId} incomeId={modal.incomeId} onDone={closeModal} />
        </>
      )
    case 'payment-detail':
      return (
        <>
          <DialogHeader title="Detalle del pago" description="Lo que se recibió y sus archivos." />
          <PaymentDetail paymentId={modal.paymentId} />
        </>
      )
    case 'maintenance':
    case 'document':
      return (
        <>
          <DialogHeader
            title="Registrar mantenimiento o documento"
            description="Los valores salen del último registro del vehículo."
          />
          <div className="px-5 pt-4">
            <SegmentedControl
              label="Qué se registra"
              value={modal.kind}
              onChange={(kind) => openModal({ kind, vehicleId: modal.vehicleId })}
              options={[
                { value: 'maintenance', label: 'Mantenimiento' },
                { value: 'document', label: 'Documento' },
              ]}
            />
          </div>
          {modal.kind === 'maintenance' ? (
            <MaintenanceForm
              vehicleId={modal.vehicleId}
              service={modal.service}
              onDone={closeModal}
            />
          ) : (
            <DocumentForm
              vehicleId={modal.vehicleId}
              documentType={modal.documentType}
              onDone={closeModal}
            />
          )}
        </>
      )
    case 'visit':
      return (
        <>
          <DialogHeader
            title="Detalle del mantenimiento"
            description="Lo que se hizo y lo que costó cada servicio."
          />
          <VisitDetail vehicleId={modal.vehicleId} visitId={modal.visitId} />
        </>
      )
    case 'visit-edit':
      return (
        <>
          <DialogHeader
            title="Editar mantenimiento"
            description="Corrige los servicios, los costos o los datos de la visita."
          />
          <MaintenanceForm
            vehicleId={modal.vehicleId}
            visitId={modal.visitId}
            onDone={closeModal}
          />
        </>
      )
    case 'plan':
      return (
        <>
          <DialogHeader
            title={modal.planId ? 'Editar recordatorio' : 'Nuevo recordatorio'}
            description="Avisa cuando se acerca y se cumple solo al registrar el servicio o gasto."
          />
          <PlanForm vehicleId={modal.vehicleId} planId={modal.planId} onDone={closeModal} />
        </>
      )
    case 'expense':
      return (
        <>
          <DialogHeader
            title={modal.expenseId ? 'Editar gasto' : 'Registrar gasto'}
            description="Peajes, parqueadero, multas y todo lo que no es mantenimiento."
          />
          <ExpenseForm
            vehicleId={modal.vehicleId}
            expenseId={modal.expenseId}
            expenseType={modal.expenseType}
            onDone={closeModal}
          />
        </>
      )
    case 'refuel':
      return (
        <>
          <DialogHeader
            title={modal.refuelId ? 'Editar repostaje' : 'Registrar repostaje'}
            description="El consumo se calcula entre dos tanques llenos."
          />
          <RefuelForm vehicleId={modal.vehicleId} refuelId={modal.refuelId} onDone={closeModal} />
        </>
      )
    case 'reading':
      return (
        <>
          <DialogHeader
            title="Actualizar odómetro"
            description="Sirve para avisar a tiempo de los mantenimientos."
          />
          <ReadingForm vehicleId={modal.vehicleId} onDone={closeModal} />
        </>
      )
    case 'trip':
      return (
        <>
          <DialogHeader
            title={modal.tripId ? 'Editar ruta' : 'Registrar ruta'}
            description="Lo que recorrió el vehículo se suma a su odómetro."
          />
          <TripForm vehicleId={modal.vehicleId} tripId={modal.tripId} onDone={closeModal} />
        </>
      )
    case 'entry':
      return (
        <>
          <DialogHeader
            title="Detalle del registro"
            description="Lo que se anotó, con sus archivos."
          />
          <EntryDetail entryId={modal.entryId} onDone={closeModal} />
        </>
      )
    case 'account':
      return (
        <>
          <DialogHeader
            title="Nueva cuenta"
            description="Separa vehículos, usuarios y registros. Sirve para otra empresa."
          />
          <AccountForm />
        </>
      )
    case 'vehicle':
      return (
        <>
          <DialogHeader
            title={modal.vehicleId ? 'Editar vehículo' : 'Nuevo vehículo'}
            description={
              modal.vehicleId
                ? 'Sus datos, si está en servicio o borrarlo del todo.'
                : 'Con su conductor y contrato, si ya los tiene.'
            }
          />
          {modal.vehicleId ? (
            <VehicleEditForm vehicleId={modal.vehicleId} onDone={closeModal} />
          ) : (
            <VehicleForm onDone={closeModal} />
          )}
        </>
      )
    case 'person':
      return (
        <>
          <DialogHeader
            title={`${modal.personId ? 'Editar' : 'Nuevo'} ${modal.access ? 'usuario' : 'conductor'}`}
            description="La misma ficha sirve en Conductores y en Usuarios."
          />
          <PersonForm personId={modal.personId} access={modal.access} onDone={closeModal} />
        </>
      )
    case 'profile':
      return (
        <>
          <DialogHeader
            title={modal.profileId ? 'Perfil de acceso' : 'Nuevo perfil de acceso'}
            description="Qué puede ver y hacer quien lo tenga."
          />
          <ProfileForm profileId={modal.profileId} onDone={closeModal} />
        </>
      )
    case 'list-item':
      return (
        <>
          <DialogHeader
            title={modal.itemId ? 'Editar elemento' : 'Agregar a la lista'}
            description={account.lists.find((l) => l.value === modal.list)?.label ?? ''}
          />
          <ListItemForm list={modal.list} itemId={modal.itemId} onDone={closeModal} />
        </>
      )
    case 'checklist':
      return (
        <>
          <DialogHeader
            title={modal.checklistId ? 'Editar checklist' : 'Llenar checklist'}
            description={
              modal.checklistId
                ? 'Corrige las respuestas o los datos de la inspección.'
                : 'Responde cómo está el vehículo y agrega fotos si hace falta.'
            }
          />
          <ChecklistForm
            vehicleId={modal.vehicleId}
            checklistId={modal.checklistId}
            onDone={closeModal}
          />
        </>
      )
    case 'checklist-detail':
      return (
        <>
          <DialogHeader
            title="Detalle del checklist"
            description="Lo que se respondió y qué cambió desde el anterior."
          />
          <ChecklistDetail checklistId={modal.checklistId} />
        </>
      )
    case 'checklist-form':
      return (
        <>
          <DialogHeader
            title={modal.formId ? 'Formulario de checklist' : 'Nuevo formulario de checklist'}
            description="Las preguntas que se responden en cada inspección."
          />
          <ChecklistBuilder formId={modal.formId} onDone={closeModal} />
        </>
      )
    case 'contract':
      return (
        <>
          <DialogHeader
            title="Asignar conductor"
            description="Quién recibe el vehículo, desde cuándo y cuánto paga."
          />
          <ContractForm vehicleId={modal.vehicleId} onDone={closeModal} />
        </>
      )
    case 'contract-close':
      return (
        <>
          <DialogHeader
            title="Cerrar contrato"
            description="Cuando el conductor devuelve el vehículo."
          />
          <CloseContractForm vehicleId={modal.vehicleId} onDone={closeModal} />
        </>
      )
    case 'rate':
      return (
        <>
          <DialogHeader
            title="Cambiar tarifa"
            description="Desde la fecha que elijas. Lo anterior no cambia."
          />
          <RateForm vehicleId={modal.vehicleId} onDone={closeModal} />
        </>
      )
    case 'day-rate':
      return (
        <>
          <DialogHeader
            title="Cambiar la cuota de unos días"
            description="Un festivo, un día de descanso o un acuerdo puntual."
          />
          <DayRateForm vehicleId={modal.vehicleId} date={modal.date} onDone={closeModal} />
        </>
      )
    case 'extra-charge':
      return (
        <>
          <DialogHeader
            title={modal.chargeId ? 'Editar cobro adicional' : 'Agregar cobro adicional'}
            description="Daños, patios, multas u otros conceptos fuera de la tarifa. Se suman a la deuda del conductor."
          />
          <ExtraChargeForm
            contractId={modal.contractId}
            chargeId={modal.chargeId}
            onDone={closeModal}
          />
        </>
      )
    case 'deposit-target':
      return (
        <>
          <DialogHeader
            title="Depósito acordado"
            description="Garantía reembolsable que el conductor puede completar en uno o varios abonos."
          />
          <DepositTargetForm contractId={modal.contractId} onDone={closeModal} />
        </>
      )
  }
}
