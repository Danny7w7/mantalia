import * as TooltipPrimitive from '@radix-ui/react-tooltip'
import type { ReactNode } from 'react'

export const TooltipProvider = TooltipPrimitive.Provider

interface TooltipProps {
  label: string
  side?: 'top' | 'right' | 'bottom' | 'left'
  /** Con `false` muestra solo el contenido, sin ayuda. */
  enabled?: boolean
  children: ReactNode
}

export function Tooltip({ label, side = 'top', enabled = true, children }: TooltipProps) {
  if (!enabled) return children
  return (
    <TooltipPrimitive.Root>
      <TooltipPrimitive.Trigger asChild>{children}</TooltipPrimitive.Trigger>
      <TooltipPrimitive.Portal>
        <TooltipPrimitive.Content
          side={side}
          sideOffset={8}
          className="z-50 max-w-64 rounded-md border border-line-strong bg-elevated px-2.5 py-1.5 text-xs text-ink"
        >
          {label}
        </TooltipPrimitive.Content>
      </TooltipPrimitive.Portal>
    </TooltipPrimitive.Root>
  )
}
