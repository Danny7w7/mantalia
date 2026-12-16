import * as SelectPrimitive from '@radix-ui/react-select'
import { Check, ChevronDown } from 'lucide-react'
import { fieldClass } from '@/components/ui/input'
import { cn } from '@/lib/utils'

interface SelectProps<T extends string> {
  id?: string
  'aria-label'?: string
  value: T
  onValueChange: (value: T) => void
  options: { value: T; label: string }[]
  disabled?: boolean
}

/** Selector de una opción, con la forma de las primitivas de shadcn/ui. */
export function Select<T extends string>({
  id,
  value,
  onValueChange,
  options,
  disabled,
  ...props
}: SelectProps<T>) {
  return (
    <SelectPrimitive.Root
      disabled={disabled}
      value={value}
      onValueChange={(next) => onValueChange(next as T)}
    >
      <SelectPrimitive.Trigger
        id={id}
        {...props}
        className={cn(
          fieldClass,
          'flex items-center justify-between gap-2 text-left disabled:opacity-60',
        )}
      >
        <span className="truncate">
          <SelectPrimitive.Value />
        </span>
        <SelectPrimitive.Icon>
          <ChevronDown className="size-4 text-ink-secondary" />
        </SelectPrimitive.Icon>
      </SelectPrimitive.Trigger>
      <SelectPrimitive.Portal>
        <SelectPrimitive.Content
          position="popper"
          sideOffset={4}
          className="z-50 max-h-72 w-[--radix-select-trigger-width] overflow-hidden rounded-lg border border-line-strong bg-elevated data-[state=open]:animate-in data-[state=open]:fade-in-0"
        >
          <SelectPrimitive.Viewport className="p-1">
            {options.map((option) => (
              <SelectPrimitive.Item
                key={option.value}
                value={option.value}
                className="flex h-9 cursor-pointer select-none items-center justify-between gap-2 rounded-md px-2 text-sm text-ink outline-none data-[highlighted]:bg-line"
              >
                <SelectPrimitive.ItemText>{option.label}</SelectPrimitive.ItemText>
                <SelectPrimitive.ItemIndicator>
                  <Check className="size-4 text-cyan" />
                </SelectPrimitive.ItemIndicator>
              </SelectPrimitive.Item>
            ))}
          </SelectPrimitive.Viewport>
        </SelectPrimitive.Content>
      </SelectPrimitive.Portal>
    </SelectPrimitive.Root>
  )
}
