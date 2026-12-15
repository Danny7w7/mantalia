import { Slot } from '@radix-ui/react-slot'
import { cva, type VariantProps } from 'class-variance-authority'
import type { ComponentProps } from 'react'
import { cn } from '@/lib/utils'

const buttonVariants = cva(
  'inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-lg text-sm font-medium transition-colors disabled:pointer-events-none disabled:text-ink-muted [&_svg]:size-4 [&_svg]:shrink-0',
  {
    variants: {
      variant: {
        /** Volt Lime: solo la acción principal de la vista y el botón de guardar. */
        primary: 'bg-brand font-semibold text-brand-on hover:bg-brand-hover disabled:bg-elevated',
        outline:
          'border border-line bg-surface text-ink hover:border-line-strong hover:bg-elevated',
        ghost: 'text-ink-secondary hover:bg-elevated hover:text-ink',
        link: 'h-auto rounded !px-0 text-cyan underline-offset-4 hover:underline',
      },
      size: {
        default: 'h-9 px-4',
        sm: 'h-8 px-3 text-xs',
        touch: 'h-11 px-4',
        icon: 'size-9',
      },
    },
    defaultVariants: { variant: 'outline', size: 'default' },
  },
)

interface ButtonProps extends ComponentProps<'button'>, VariantProps<typeof buttonVariants> {
  asChild?: boolean
}

export function Button({ className, variant, size, asChild, type, ...props }: ButtonProps) {
  const Component = asChild ? Slot : 'button'
  return (
    <Component
      type={asChild ? undefined : (type ?? 'button')}
      className={cn(buttonVariants({ variant, size }), className)}
      {...props}
    />
  )
}
