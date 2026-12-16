import { Button } from '@/components/ui/button'

interface SaveBarProps {
  label: string
  busy: boolean
  failure: string
  /** Cuando no es la acción principal de la vista. */
  secondary?: boolean
}

/** Pie de los formularios que van en la página y no en un diálogo. */
export function SaveBar({ label, busy, failure, secondary }: SaveBarProps) {
  return (
    <div className="flex flex-wrap items-center justify-end gap-x-4 gap-y-3 border-t border-line px-5 py-4">
      {failure && (
        <p role="alert" className="mr-auto text-xs text-danger">
          {failure}
        </p>
      )}
      <Button
        type="submit"
        variant={secondary ? 'outline' : 'primary'}
        disabled={busy}
        className="h-11 w-full sm:h-10 sm:w-auto"
      >
        {busy ? 'Guardando…' : label}
      </Button>
    </div>
  )
}
