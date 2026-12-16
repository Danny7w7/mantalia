import { lazy } from 'react'
import { BrowserRouter, Navigate, Route, Routes } from 'react-router'
import { AppLayout } from '@/components/layout/app-layout'
import { Toaster } from '@/components/ui/toaster'
import { TooltipProvider } from '@/components/ui/tooltip'
import { Conductores } from '@/pages/conductores'
import { Configuracion } from '@/pages/configuracion'
import { Documentos } from '@/pages/documentos'
import { Historico } from '@/pages/historico'
import { Resumen } from '@/pages/resumen'
import { Usuarios } from '@/pages/usuarios'
import { Vehiculos } from '@/pages/vehiculos'
import { FleetProvider } from '@/store/fleet-store'
import { UiProvider } from '@/store/ui-store'

// Estas traen Recharts, que pesa más que el resto de la app.
const Recaudo = lazy(() => import('@/pages/recaudo'))
const Informes = lazy(() => import('@/pages/informes'))
const Mantenimiento = lazy(() => import('@/pages/mantenimiento'))

export function App() {
  return (
    <BrowserRouter basename={import.meta.env.BASE_URL.replace(/\/$/, '')}>
      <FleetProvider>
        <UiProvider>
          <TooltipProvider delayDuration={200}>
            <Routes>
              <Route element={<AppLayout />}>
                <Route index element={<Resumen />} />
                <Route path="vehiculos" element={<Vehiculos />} />
                <Route path="recaudo" element={<Recaudo />} />
                <Route path="mantenimiento" element={<Mantenimiento />} />
                <Route path="documentos" element={<Documentos />} />
                <Route path="conductores" element={<Conductores />} />
                <Route path="historico" element={<Historico />} />
                <Route path="informes/:tab?" element={<Informes />} />
                <Route path="usuarios/:tab?" element={<Usuarios />} />
                <Route path="configuracion/:tab?/:list?" element={<Configuracion />} />
                <Route path="*" element={<Navigate to="/" replace />} />
              </Route>
            </Routes>
            <Toaster />
          </TooltipProvider>
        </UiProvider>
      </FleetProvider>
    </BrowserRouter>
  )
}
