import {
  Banknote,
  Car,
  ChartColumn,
  FileText,
  History,
  LayoutDashboard,
  Settings,
  UserCog,
  Users,
  Wrench,
  type LucideIcon,
} from 'lucide-react'
import { OFFLINE } from '@/data/api'
import { account } from '@/lib/account'

export interface NavItem {
  path: string
  label: string
  icon: LucideIcon
}

export const NAVIGATION: NavItem[] = [
  { path: '/', label: 'Resumen', icon: LayoutDashboard },
  { path: '/vehiculos', label: 'Vehículos', icon: Car },
  { path: '/recaudo', label: 'Recaudo y Pagos', icon: Banknote },
  { path: '/mantenimiento', label: 'Mantenimiento', icon: Wrench },
  { path: '/documentos', label: 'Documentos', icon: FileText },
  { path: '/conductores', label: 'Conductores', icon: Users },
  ...(OFFLINE ? [] : [{ path: '/historico', label: 'Histórico', icon: History }]),
  ...(OFFLINE || !account.canReport
    ? []
    : [{ path: '/informes', label: 'Informes', icon: ChartColumn }]),
  ...(OFFLINE || !(account.canSeeMembers || account.canSeeProfiles)
    ? []
    : [{ path: '/usuarios', label: 'Usuarios', icon: UserCog }]),
  ...(OFFLINE ? [] : [{ path: '/configuracion', label: 'Configuración', icon: Settings }]),
]
