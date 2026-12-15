import containerQueries from '@tailwindcss/container-queries'
import type { Config } from 'tailwindcss'
import animate from 'tailwindcss-animate'

/**
 * Las variables guardan el color en hexadecimal (tal como lo pide
 * SYSTEM_RULES.md); color-mix es lo que permite usar opacidades: `bg-danger/12`.
 */
const token = (name: string) =>
  `color-mix(in srgb, var(--${name}) calc(<alpha-value> * 100%), transparent)`

const canvas = token('bg-canvas')
const surface = token('bg-surface')
const elevated = token('bg-elevated')
const line = token('border-subtle')
const lineStrong = token('border-focus')
const brand = token('brand-primary')
const onBrand = token('brand-on-primary')
const ink = token('text-primary')
const inkSecondary = token('text-secondary')
const danger = token('status-danger')

export default {
  darkMode: 'class',
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      colors: {
        canvas,
        surface,
        elevated,
        line: { DEFAULT: line, strong: lineStrong },
        brand: { DEFAULT: brand, hover: token('brand-primary-hover'), on: onBrand },
        cyan: token('brand-secondary'),
        ink: { DEFAULT: ink, secondary: inkSecondary, muted: token('text-muted') },
        active: token('status-active'),
        warning: token('status-warning'),
        danger,
        idle: token('status-idle'),

        // Nombres que usa shadcn/ui, para que los componentes que se agreguen
        // con su CLI salgan con esta misma paleta.
        background: canvas,
        foreground: ink,
        card: { DEFAULT: surface, foreground: ink },
        popover: { DEFAULT: elevated, foreground: ink },
        primary: { DEFAULT: brand, foreground: onBrand },
        secondary: { DEFAULT: elevated, foreground: ink },
        muted: { DEFAULT: elevated, foreground: inkSecondary },
        accent: { DEFAULT: elevated, foreground: ink },
        destructive: { DEFAULT: danger, foreground: ink },
        border: line,
        input: line,
        ring: lineStrong,
      },
      opacity: { 12: '0.12' },
      fontFamily: {
        sans: ['"Inter Variable"', 'Inter', 'system-ui', 'sans-serif'],
        mono: ['"JetBrains Mono Variable"', '"JetBrains Mono"', 'ui-monospace', 'monospace'],
      },
    },
  },
  plugins: [animate, containerQueries],
} satisfies Config
