import {
  Banknote,
  Car,
  FileText,
  LayoutDashboard,
  Users,
  Wrench,
  type LucideIcon,
} from 'lucide-react'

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
]
