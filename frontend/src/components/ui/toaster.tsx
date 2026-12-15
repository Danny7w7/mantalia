import { CircleAlert, CircleCheck } from 'lucide-react'
import { Toaster as Sonner } from 'sonner'

export function Toaster() {
  return (
    <Sonner
      theme="dark"
      position="bottom-right"
      // Sonner trae su propia fuente del sistema; aquí se usa la de la app.
      style={{ fontFamily: 'inherit' }}
      icons={{
        success: <CircleCheck className="size-5 text-active" />,
        error: <CircleAlert className="size-5 text-danger" />,
      }}
      toastOptions={{
        unstyled: true,
        classNames: {
          toast:
            'flex w-full items-center gap-3 rounded-xl border border-line-strong bg-elevated px-4 py-3 text-sm text-ink tabular-nums sm:w-[--width]',
          title: 'font-medium',
          description: 'mt-0.5 text-xs !text-ink-secondary',
          content: 'min-w-0 flex-1',
          actionButton:
            'shrink-0 rounded-md border border-line-strong px-2.5 py-1.5 text-xs font-medium text-cyan transition-colors hover:bg-line',
        },
      }}
    />
  )
}
