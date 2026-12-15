import * as DialogPrimitive from '@radix-ui/react-dialog'
import { X } from 'lucide-react'
import type { ComponentProps } from 'react'
import { cn } from '@/lib/utils'

export const Dialog = DialogPrimitive.Root
export const DialogClose = DialogPrimitive.Close

export function DialogOverlay({
  className,
  ...props
}: ComponentProps<typeof DialogPrimitive.Overlay>) {
  return (
    <DialogPrimitive.Overlay
      className={cn(
        'fixed inset-0 z-50 bg-canvas/80 data-[state=open]:animate-in data-[state=closed]:animate-out data-[state=closed]:fade-out-0 data-[state=open]:fade-in-0',
        className,
      )}
      {...props}
    />
  )
}

export function DialogCloseButton({ className }: { className?: string }) {
  return (
    <DialogPrimitive.Close
      className={cn(
        'inline-flex size-9 shrink-0 items-center justify-center rounded-lg text-ink-secondary transition-colors hover:bg-elevated hover:text-ink',
        className,
      )}
      aria-label="Cerrar"
    >
      <X className="size-4" />
    </DialogPrimitive.Close>
  )
}

/**
 * El foco inicial va al control marcado con `data-autofocus`. El `autoFocus` de
 * React no sirve aquí: si el diálogo se abre desde un menú, este se lo quita.
 */
function focusMarked(event: Event) {
  const target = (event.currentTarget as HTMLElement).querySelector<HTMLElement>('[data-autofocus]')
  if (!target) return
  event.preventDefault()
  target.focus()
}

/** En celular ocupa el ancho y se apoya abajo, al alcance del pulgar. */
export function DialogContent({
  className,
  children,
  ...props
}: ComponentProps<typeof DialogPrimitive.Content>) {
  return (
    <DialogPrimitive.Portal>
      <DialogOverlay />
      <DialogPrimitive.Content
        onOpenAutoFocus={focusMarked}
        className={cn(
          'scrollbar-slim fixed inset-x-0 bottom-0 z-50 focus-visible:outline-none max-h-[92dvh] overflow-y-auto rounded-t-2xl border border-line bg-surface duration-200',
          'data-[state=open]:animate-in data-[state=closed]:animate-out data-[state=closed]:fade-out-0 data-[state=open]:fade-in-0 data-[state=open]:slide-in-from-bottom-4',
          'sm:bottom-auto sm:left-1/2 sm:right-auto sm:top-1/2 sm:w-full sm:max-w-lg sm:-translate-x-1/2 sm:-translate-y-1/2 sm:rounded-2xl sm:data-[state=open]:slide-in-from-bottom-0 sm:data-[state=open]:zoom-in-95',
          className,
        )}
        {...props}
      >
        {children}
      </DialogPrimitive.Content>
    </DialogPrimitive.Portal>
  )
}

export function DialogHeader({ title, description }: { title: string; description: string }) {
  return (
    <div className="flex items-start justify-between gap-4 px-5 pt-5">
      <div className="space-y-1">
        <DialogPrimitive.Title className="text-base font-semibold text-ink">
          {title}
        </DialogPrimitive.Title>
        <DialogPrimitive.Description className="text-xs text-ink-secondary">
          {description}
        </DialogPrimitive.Description>
      </div>
      <DialogCloseButton className="-mr-2 -mt-2" />
    </div>
  )
}
