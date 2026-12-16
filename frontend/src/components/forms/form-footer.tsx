import type { ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import { DialogClose } from '@/components/ui/dialog'

interface FormFooterProps {
  submit: string
  /** Mientras el servidor responde, para no enviar dos veces. */
  busy?: boolean
  children?: ReactNode
}

/** Queda pegado abajo para que guardar esté siempre a la vista. */
export function FormFooter({ submit, busy, children }: FormFooterProps) {
  return (
    <div className="sticky bottom-0 space-y-3 border-t border-line bg-surface px-5 py-4">
      {children}
      <div className="flex gap-3">
        <DialogClose asChild>
          <Button className="h-11 sm:h-10">Cancelar</Button>
        </DialogClose>
        <Button type="submit" variant="primary" disabled={busy} className="h-11 flex-1 sm:h-10">
          {busy ? 'Guardando…' : submit}
        </Button>
      </div>
    </div>
  )
}
