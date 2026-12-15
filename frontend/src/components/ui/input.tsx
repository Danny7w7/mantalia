import type { ComponentProps } from 'react'
import { cn } from '@/lib/utils'

// 16 px en celular: con menos, iOS hace zoom al enfocar el campo.
export const fieldClass =
  'h-10 w-full rounded-lg border border-line bg-canvas px-3 text-base text-ink sm:text-sm transition-colors hover:border-line-strong focus:bg-elevated focus-visible:outline-offset-0 disabled:cursor-not-allowed disabled:text-ink-muted aria-[invalid=true]:border-danger'

export function Input({ className, ...props }: ComponentProps<'input'>) {
  return <input className={cn(fieldClass, className)} {...props} />
}
