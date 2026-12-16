import { Check } from 'lucide-react'
import { useId } from 'react'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { Textarea } from '@/components/ui/textarea'
import { toggleOption } from '@/lib/checklist'
import { cn } from '@/lib/utils'
import type { Question } from '@/types/server'

/** `Select` no admite una opción vacía. Ninguna de la lista es solo un espacio. */
const NONE = ' '

interface QuestionFieldProps {
  question: Question
  number: number
  value: string[]
  onChange: (value: string[]) => void
  error?: string | false
}

/** Una pregunta de un checklist, con opciones fáciles de tocar en el celular. */
export function QuestionField({ question, number, value, onChange, error }: QuestionFieldProps) {
  const id = useId()
  const { kind, label, options, required } = question
  const several = kind === 'checkbox'
  const described = {
    'aria-labelledby': `${id}-label`,
    'aria-describedby': error ? `${id}-error` : undefined,
  }

  const control = () => {
    switch (kind) {
      case 'text':
        return (
          <Input
            {...described}
            aria-invalid={Boolean(error)}
            name={question.id}
            value={value[0] ?? ''}
            maxLength={200}
            autoComplete="off"
            onChange={(event) => onChange([event.target.value])}
          />
        )
      case 'textarea':
        return (
          <Textarea
            {...described}
            aria-invalid={Boolean(error)}
            name={question.id}
            rows={3}
            value={value[0] ?? ''}
            maxLength={2000}
            onChange={(event) => onChange([event.target.value])}
          />
        )
      case 'select':
        return (
          <Select
            aria-label={label}
            value={value[0] ?? NONE}
            options={[
              { value: NONE, label: 'Sin responder' },
              ...options.map((option) => ({ value: option, label: option })),
            ]}
            onValueChange={(next) => onChange(next === NONE ? [] : [next])}
          />
        )
      default:
        return (
          <div role="group" {...described} className="grid grid-cols-2 gap-2">
            {options.map((option) => {
              const chosen = value.includes(option)
              return (
                <button
                  key={option}
                  type="button"
                  aria-pressed={chosen}
                  onClick={() => onChange(toggleOption(question, value, option))}
                  className={cn(
                    'flex min-h-12 items-center gap-2.5 rounded-lg border px-3 py-2 text-left text-sm font-medium transition-colors',
                    chosen
                      ? 'border-cyan bg-elevated text-ink'
                      : 'border-line bg-canvas text-ink-secondary hover:border-line-strong hover:text-ink',
                    error && 'border-danger',
                  )}
                >
                  <span
                    aria-hidden="true"
                    className={cn(
                      'flex size-5 shrink-0 items-center justify-center border',
                      several ? 'rounded' : 'rounded-full',
                      chosen ? 'border-cyan bg-cyan text-canvas' : 'border-line-strong',
                    )}
                  >
                    {chosen && <Check className="size-3.5" strokeWidth={3} />}
                  </span>
                  <span className="min-w-0 break-words">{option}</span>
                </button>
              )
            })}
          </div>
        )
    }
  }

  return (
    <div data-question={question.id} className="space-y-2">
      <p id={`${id}-label`} className="text-sm font-medium text-ink">
        <span className="tabular-nums text-ink-secondary">{number}.</span> {label}
        {!required && <span className="font-normal text-ink-secondary"> (opcional)</span>}
      </p>
      {several && <p className="text-xs text-ink-secondary">Puedes marcar varias.</p>}
      {control()}
      {error && (
        <p id={`${id}-error`} role="alert" className="text-xs text-danger">
          {error}
        </p>
      )}
    </div>
  )
}
