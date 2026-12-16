import { SearchX } from 'lucide-react'
import { EmptyState } from '@/components/fleet/empty-state'
import { Button } from '@/components/ui/button'
import { useUi } from '@/store/ui-store'

/** Cuando el buscador global deja la vista vacía, dice por qué y cómo salir. */
export function NoResults({
  description = 'Se busca por placa o por nombre del conductor en la vista actual.',
}: {
  description?: string
}) {
  const { query, setQuery } = useUi()
  return (
    <EmptyState
      icon={SearchX}
      title={`Sin resultados para «${query.trim()}»`}
      description={description}
      action={
        <Button size="sm" onClick={() => setQuery('')}>
          Limpiar búsqueda
        </Button>
      }
    />
  )
}
