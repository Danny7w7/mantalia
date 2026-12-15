import { Command } from 'cmdk'
import { Check, ChevronDown, Plus } from 'lucide-react'
import { useState } from 'react'
import { Button } from '@/components/ui/button'
import { fieldClass, Input } from '@/components/ui/input'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { serviceKey, serviceLabel } from '@/lib/catalog'
import { normalize } from '@/lib/format'
import { namedService, serviceChoices } from '@/lib/services'
import { cn } from '@/lib/utils'
import { useFleet } from '@/store/fleet-store'

interface ServicePickerProps {
  id?: string
  /** Clave del servicio, como la da `serviceKey`. */
  value: string
  onChange: (key: string) => void
  'aria-label'?: string
  'aria-invalid'?: boolean
  'aria-describedby'?: string
}

/** Elegir un servicio por su nombre o agregar uno que no está en la lista. */
export function ServicePicker({ value, onChange, ...props }: ServicePickerProps) {
  const { data, dispatch } = useFleet()
  const [open, setOpen] = useState(false)
  const [search, setSearch] = useState('')
  /** Nombre del servicio que se está agregando; `null` mientras se ve la lista. */
  const [draft, setDraft] = useState<string | null>(null)

  const choices = serviceChoices(data.services)
  const selected = choices.get(value)
  const matches = [...choices]
    .map(([key, ref]) => ({ key, label: serviceLabel(ref) }))
    .filter(({ label }) => normalize(label).includes(normalize(search)))
    .sort((a, b) => a.label.localeCompare(b.label, 'es'))

  const toggle = (next: boolean) => {
    setOpen(next)
    setSearch('')
    setDraft(null)
  }
  const choose = (key: string) => {
    onChange(key)
    toggle(false)
  }
  const add = () => {
    if (!draft?.trim()) return
    // Si ya existe con ese nombre, se elige en vez de repetirlo.
    const service = namedService(draft, choices)
    const key = serviceKey(service)
    if (!choices.has(key)) dispatch({ type: 'service/added', service })
    choose(key)
  }

  return (
    // `modal` permite desplazar la lista dentro del diálogo.
    <Popover modal open={open} onOpenChange={toggle}>
      <PopoverTrigger asChild>
        <button
          type="button"
          className={cn(fieldClass, 'flex items-center justify-between gap-2 text-left')}
          {...props}
        >
          <span className="truncate">
            {selected ? (
              serviceLabel(selected)
            ) : (
              <span className="text-ink-muted">Elegir servicio</span>
            )}
          </span>
          <ChevronDown className="size-4 shrink-0 text-ink-secondary" aria-hidden="true" />
        </button>
      </PopoverTrigger>
      <PopoverContent>
        {draft === null ? (
          <>
            <Command shouldFilter={false} label="Buscar servicio">
              <Command.Input
                value={search}
                onValueChange={setSearch}
                placeholder="Buscar servicio"
                className="h-10 w-full border-b border-line-strong bg-transparent px-3 text-sm text-ink outline-none"
              />
              <Command.List className="scrollbar-slim max-h-56 overflow-y-auto p-1">
                {matches.length === 0 && (
                  <p className="px-3 py-6 text-center text-xs text-ink-secondary">Sin resultados</p>
                )}
                {matches.map(({ key, label }) => (
                  <Command.Item
                    key={key}
                    value={key}
                    onSelect={() => choose(key)}
                    className="flex min-h-9 cursor-pointer items-center justify-between gap-2 rounded-md px-2 text-sm text-ink data-[selected=true]:bg-line"
                  >
                    <span className="min-w-0 flex-1 truncate">{label}</span>
                    {key === value && <Check className="size-4 shrink-0 text-cyan" />}
                  </Command.Item>
                ))}
              </Command.List>
            </Command>
            <div className="border-t border-line-strong p-1">
              <Button
                variant="ghost"
                className="w-full justify-start px-2 text-cyan hover:text-cyan"
                onClick={() => setDraft(search.trim())}
              >
                <Plus /> Agregar servicio
              </Button>
            </div>
          </>
        ) : (
          <div className="space-y-3 p-3">
            <Input
              autoFocus
              aria-label="Nombre del servicio"
              placeholder="Nombre del servicio"
              value={draft}
              maxLength={60}
              autoComplete="off"
              onChange={(event) => setDraft(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== 'Enter') return
                event.preventDefault()
                add()
              }}
            />
            <div className="flex justify-end gap-2">
              <Button variant="ghost" size="sm" onClick={() => setDraft(null)}>
                Volver
              </Button>
              <Button size="sm" disabled={!draft.trim()} onClick={add}>
                Agregar
              </Button>
            </div>
          </div>
        )}
      </PopoverContent>
    </Popover>
  )
}
