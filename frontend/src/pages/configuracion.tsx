import { useEffect } from 'react'
import { Navigate, useNavigate, useParams } from 'react-router'
import { toast } from 'sonner'
import { FilterChips } from '@/components/fleet/filter-chips'
import { AccountSettings, SAVED_KEY } from '@/components/settings/account-settings'
import { Accounts } from '@/components/settings/accounts'
import { Changes } from '@/components/settings/changes'
import { Files } from '@/components/settings/files'
import { Lists } from '@/components/settings/lists'
import { MyUser } from '@/components/settings/my-user'
import { account } from '@/lib/account'

/** Es una página del servidor, no una ruta de esta app. */
const CHECKLISTS = '/settings/forms'

const SECTIONS = [
  { value: '', label: 'Mi usuario' },
  ...(account.isAdmin ? [{ value: 'cuenta', label: 'Cuenta' }] : []),
  ...(account.lists.length > 0 ? [{ value: 'listas', label: 'Listas' }] : []),
  ...(account.canSeeChecklists ? [{ value: CHECKLISTS, label: 'Checklists' }] : []),
  ...(account.isAdmin
    ? [
        { value: 'archivos', label: 'Archivos' },
        { value: 'cambios', label: 'Historial de cambios' },
      ]
    : []),
  { value: 'cuentas', label: 'Mis cuentas' },
]

function Section({ tab, list }: { tab: string; list?: string }) {
  switch (tab) {
    case 'cuenta':
      return <AccountSettings />
    case 'listas':
      return <Lists list={list} />
    case 'archivos':
      return <Files />
    case 'cambios':
      return <Changes />
    case 'cuentas':
      return <Accounts />
    default:
      return <MyUser />
  }
}

export function Configuracion() {
  const { tab = '', list } = useParams()
  const navigate = useNavigate()

  useEffect(() => {
    // Guardar la cuenta recarga la app, porque cambian los formatos.
    if (!sessionStorage.getItem(SAVED_KEY)) return
    sessionStorage.removeItem(SAVED_KEY)
    toast.success('Configuración guardada')
  }, [])

  if (!SECTIONS.some((s) => s.value === tab)) return <Navigate to="/configuracion" replace />
  return (
    <div className="space-y-5">
      <FilterChips
        label="Sección"
        value={tab}
        options={SECTIONS}
        onChange={(value) => {
          if (value === CHECKLISTS) window.location.assign(value)
          else void navigate(`/configuracion/${value}`)
        }}
      />
      <Section tab={tab} list={list} />
    </div>
  )
}
