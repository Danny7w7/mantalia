import type { ComponentProps } from 'react'
import { fieldClass } from '@/components/ui/input'
import { cn } from '@/lib/utils'

export function Textarea({ className, ...props }: ComponentProps<'textarea'>) {
  return <textarea className={cn(fieldClass, 'h-auto resize-y py-2', className)} {...props} />
}
