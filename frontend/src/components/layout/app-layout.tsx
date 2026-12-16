import { TriangleAlert } from 'lucide-react'
import { Suspense, useEffect, useRef, useState } from 'react'
import { Outlet, useLocation } from 'react-router'
import { VehicleDrawer } from '@/components/drawer/vehicle-drawer'
import { EmptyState } from '@/components/fleet/empty-state'
import { Modals } from '@/components/forms/modals'
import { NAVIGATION } from '@/components/layout/navigation'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { Sidebar, SidebarNav } from '@/components/layout/sidebar'
import { Topbar } from '@/components/layout/topbar'
import { Button } from '@/components/ui/button'
import { Sheet, SheetContent, SheetDescription, SheetTitle } from '@/components/ui/sheet'
import { useFleet } from '@/store/fleet-store'

const SIDEBAR_KEY = 'mantalia:sidebar'

/** Sin una preferencia guardada, en pantallas medianas arranca contraído. */
function initialCollapsed(): boolean {
  const saved = localStorage.getItem(SIDEBAR_KEY)
  return saved ? saved === 'collapsed' : window.innerWidth < 1280
}

export function AppLayout() {
  const { pathname } = useLocation()
  const { status, reload } = useFleet()
  const [collapsed, setCollapsed] = useState(initialCollapsed)
  const [menuOpen, setMenuOpen] = useState(false)
  const main = useRef<HTMLElement>(null)
  const title =
    NAVIGATION.find((item) => item.path === `/${pathname.split('/')[1]}`)?.label ?? 'Mantalia'

  useEffect(() => {
    document.title = title === 'Mantalia' ? title : `${title} · Mantalia`
    main.current?.scrollTo(0, 0)
  }, [title])

  const toggle = () => {
    localStorage.setItem(SIDEBAR_KEY, collapsed ? 'expanded' : 'collapsed')
    setCollapsed(!collapsed)
  }

  return (
    <div className="flex h-full">
      <Sidebar collapsed={collapsed} onToggle={toggle} />
      <Sheet open={menuOpen} onOpenChange={setMenuOpen}>
        <SheetContent side="left" className="w-64 md:hidden">
          <SheetTitle className="sr-only">Menú</SheetTitle>
          <SheetDescription className="sr-only">Secciones de la aplicación</SheetDescription>
          <SidebarNav onNavigate={() => setMenuOpen(false)} />
        </SheetContent>
      </Sheet>

      <div className="flex min-w-0 flex-1 flex-col">
        <Topbar title={title} onOpenMenu={() => setMenuOpen(true)} />
        {/* `relative`: los textos solo para lectores de pantalla no estiran la página. */}
        <main ref={main} className="scrollbar-slim relative flex-1 overflow-y-auto p-4 md:p-6">
          <div className="mx-auto max-w-[1440px]">
            {status === 'loading' && <PageSkeleton />}
            {status === 'error' && (
              <div className="rounded-xl border border-line bg-surface">
                <EmptyState
                  icon={TriangleAlert}
                  title="No se pudo cargar la flota"
                  description="Revisa la conexión y vuelve a intentarlo."
                  action={<Button onClick={reload}>Reintentar</Button>}
                />
              </div>
            )}
            {status === 'ready' && (
              <Suspense fallback={<PageSkeleton />}>
                <Outlet />
              </Suspense>
            )}
          </div>
        </main>
      </div>

      <VehicleDrawer />
      <Modals />
    </div>
  )
}
