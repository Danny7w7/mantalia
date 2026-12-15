import * as DialogPrimitive from '@radix-ui/react-dialog'
import { cva, type VariantProps } from 'class-variance-authority'
import type { ComponentProps } from 'react'
import { DialogOverlay } from '@/components/ui/dialog'
import { cn } from '@/lib/utils'

export const Sheet = DialogPrimitive.Root
export const SheetTitle = DialogPrimitive.Title
export const SheetDescription = DialogPrimitive.Description

const sheetVariants = cva(
  'fixed inset-y-0 z-50 flex flex-col border-line focus-visible:outline-none bg-surface duration-200 data-[state=open]:animate-in data-[state=closed]:animate-out',
  {
    variants: {
      side: {
        left: 'left-0 border-r data-[state=closed]:slide-out-to-left data-[state=open]:slide-in-from-left',
        right:
          'right-0 border-l data-[state=closed]:slide-out-to-right data-[state=open]:slide-in-from-right',
      },
    },
  },
)

type SheetContentProps = ComponentProps<typeof DialogPrimitive.Content> &
  Required<Pick<VariantProps<typeof sheetVariants>, 'side'>>

export function SheetContent({ side, className, ...props }: SheetContentProps) {
  return (
    <DialogPrimitive.Portal>
      <DialogOverlay />
      <DialogPrimitive.Content className={cn(sheetVariants({ side }), className)} {...props} />
    </DialogPrimitive.Portal>
  )
}
