import { TriangleAlert } from 'lucide-react'
import { EmptyState } from '@/components/fleet/empty-state'
import { Button } from '@/components/ui/button'

export function LoadError({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div className="rounded-xl border border-line bg-surface">
      <EmptyState
        icon={TriangleAlert}
        title="No se pudo cargar"
        description={message}
        action={<Button onClick={onRetry}>Reintentar</Button>}
      />
    </div>
  )
}
