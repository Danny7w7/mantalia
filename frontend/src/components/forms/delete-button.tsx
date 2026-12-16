import { Trash2 } from 'lucide-react'
import { useState } from 'react'
import { Button } from '@/components/ui/button'

/** Borra al segundo clic: con los archivos no se puede deshacer. */
export function DeleteButton({ what, onDelete }: { what: string; onDelete: () => void }) {
  const [asking, setAsking] = useState(false)
  if (!asking) {
    return (
      <Button
        variant="ghost"
        size="sm"
        className="-ml-3 text-danger hover:text-danger"
        onClick={() => setAsking(true)}
      >
        <Trash2 /> Eliminar {what}
      </Button>
    )
  }
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-line p-3">
      <p className="text-xs text-ink">Se borra con sus archivos y no se puede deshacer.</p>
      <div className="flex gap-2">
        <Button variant="ghost" size="sm" onClick={() => setAsking(false)}>
          No
        </Button>
        <Button size="sm" className="text-danger" autoFocus onClick={onDelete}>
          Sí, eliminar
        </Button>
      </div>
    </div>
  )
}
