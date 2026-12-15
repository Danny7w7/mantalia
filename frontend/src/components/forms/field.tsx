import { useId, type ReactNode } from 'react'
import { Label } from '@/components/ui/label'
import { cn } from '@/lib/utils'

interface FieldProps {
  label: string
  error?: string | null | false
  hint?: ReactNode
  /** Aviso que no impide guardar. */
  warning?: string | null | false
  className?: string
  /** Recibe el id y los atributos que conectan el control con su error. */
  children: (control: {
    id: string
    'aria-invalid': boolean
    'aria-describedby': string | undefined
  }) => ReactNode
}

export function Field({ label, error, hint, warning, className, children }: FieldProps) {
  const id = useId()
  const message = error || warning || hint
  return (
    <div className={cn('min-w-0 space-y-1.5', className)}>
      <Label htmlFor={id}>{label}</Label>
      {children({
        id,
        'aria-invalid': Boolean(error),
        'aria-describedby': message ? `${id}-message` : undefined,
      })}
      {message && (
        <p
          id={`${id}-message`}
          role={error ? 'alert' : undefined}
          className={cn(
            'text-xs tabular-nums',
            error ? 'text-danger' : warning ? 'text-warning' : 'text-ink-secondary',
          )}
        >
          {message}
        </p>
      )}
    </div>
  )
}
