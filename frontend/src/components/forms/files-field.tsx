import { Camera, Paperclip, X } from 'lucide-react'
import { useRef, type ChangeEvent } from 'react'
import { Button } from '@/components/ui/button'
import { hasMouse } from '@/lib/device'
import { useFleet } from '@/store/fleet-store'

const ACCEPT = 'image/jpeg,image/png,image/webp,image/gif,application/pdf,text/plain,text/csv'

interface FilesFieldProps {
  /** Registros guardados de los que se muestran los archivos. */
  entryIds: string[]
  /** Los que se suben al guardar. */
  pending?: File[]
  onAdd: (files: File[]) => void
  /** Los guardados, si no vienen con la flota. */
  stored?: { id: string; name: string }[]
  canAdd?: boolean
  canRemove?: boolean
  onDiscard?: (file: File) => void
}

/** Fotos y recibos de un registro: los que ya tiene y los que se van a subir. */
export function FilesField({
  entryIds,
  pending = [],
  onAdd,
  onDiscard,
  stored: given,
  canAdd = true,
  canRemove = true,
}: FilesFieldProps) {
  const { data, detach } = useFleet()
  const input = useRef<HTMLInputElement>(null)
  const camera = useRef<HTMLInputElement>(null)
  const touch = !hasMouse()
  const pick = (event: ChangeEvent<HTMLInputElement>) => {
    onAdd([...(event.target.files ?? [])])
    // Para poder elegir otra vez el mismo archivo.
    event.target.value = ''
  }
  const stored = given ?? data.attachments.filter((file) => entryIds.includes(file.entryId))
  if (!canAdd && stored.length === 0) return null
  return (
    <div className="space-y-2">
      <p className="text-xs font-medium text-ink-secondary">Fotos y archivos (opcional)</p>
      {stored.length + pending.length > 0 && (
        <ul className="divide-y divide-line rounded-lg border border-line">
          {stored.map((file) => (
            <li key={file.id} className="flex items-center gap-2 py-1 pl-3 pr-1">
              <a
                href={`/attachments/${file.id}`}
                target="_blank"
                rel="noreferrer"
                className="min-w-0 flex-1 truncate text-sm text-cyan underline-offset-4 hover:underline"
              >
                {file.name}
              </a>
              {canRemove && (
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={`Borrar ${file.name}`}
                  onClick={() => {
                    if (window.confirm(`¿Borrar «${file.name}»?`)) detach(file.id)
                  }}
                >
                  <X />
                </Button>
              )}
            </li>
          ))}
          {pending.map((file, i) => (
            <li key={`${i}-${file.name}`} className="flex items-center gap-2 py-1 pl-3 pr-1">
              <span className="min-w-0 flex-1 truncate text-sm text-ink">{file.name}</span>
              <Button
                variant="ghost"
                size="icon"
                aria-label={`Quitar ${file.name}`}
                onClick={() => onDiscard?.(file)}
              >
                <X />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <input ref={input} type="file" multiple hidden accept={ACCEPT} onChange={pick} />
      {canAdd && (
        <div className="flex flex-wrap gap-2">
          {touch && (
            <>
              {/* Pedir JPEG hace que el iPhone convierta sus fotos. */}
              <input
                ref={camera}
                type="file"
                hidden
                accept="image/jpeg"
                capture="environment"
                onChange={pick}
              />
              <Button size="touch" onClick={() => camera.current?.click()}>
                <Camera /> Tomar foto
              </Button>
            </>
          )}
          <Button size={touch ? 'touch' : 'sm'} onClick={() => input.current?.click()}>
            <Paperclip /> Agregar archivo
          </Button>
        </div>
      )}
    </div>
  )
}
