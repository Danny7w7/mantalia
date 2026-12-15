import * as MenuPrimitive from '@radix-ui/react-dropdown-menu'
import type { ComponentProps } from 'react'
import { cn } from '@/lib/utils'

export const DropdownMenu = MenuPrimitive.Root
export const DropdownMenuTrigger = MenuPrimitive.Trigger

export function DropdownMenuContent({
  className,
  ...props
}: ComponentProps<typeof MenuPrimitive.Content>) {
  return (
    <MenuPrimitive.Portal>
      <MenuPrimitive.Content
        align="end"
        sideOffset={6}
        className={cn(
          'z-50 min-w-56 rounded-xl border border-line-strong bg-elevated p-1 data-[state=open]:animate-in data-[state=open]:fade-in-0 data-[state=open]:zoom-in-95',
          className,
        )}
        {...props}
      />
    </MenuPrimitive.Portal>
  )
}

export function DropdownMenuItem({
  className,
  ...props
}: ComponentProps<typeof MenuPrimitive.Item>) {
  return (
    <MenuPrimitive.Item
      className={cn(
        'flex h-10 cursor-pointer select-none items-center gap-3 rounded-lg px-3 text-sm text-ink outline-none data-[highlighted]:bg-line [&_svg]:size-4 [&_svg]:text-ink-secondary',
        className,
      )}
      {...props}
    />
  )
}

export function DropdownMenuSeparator() {
  return <MenuPrimitive.Separator className="mx-1 my-1 h-px bg-line-strong" />
}
