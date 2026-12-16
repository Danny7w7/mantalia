import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { LoadError } from '@/components/fleet/load-error'
import { Checkbox } from '@/components/forms/checkbox'
import { DeleteButton } from '@/components/forms/delete-button'
import { Field } from '@/components/forms/field'
import { FormFooter } from '@/components/forms/form-footer'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { deleteListItem, saveListItem } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { serverError } from '@/lib/server-error'
import { useFleet } from '@/store/fleet-store'
import type { ListItem, ListPage } from '@/types/server'

interface ListItemFormProps {
  list: string
  /** Sin él, agrega uno. */
  itemId?: string
  onDone: () => void
}

export function ListItemForm(props: ListItemFormProps) {
  const { data, error, retry } = useServerData<ListPage>(`lists/${props.list}`)
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="m-5 h-40" />
  const item = data.items.find((i) => i.id === props.itemId)
  if (props.itemId && !item) {
    return <LoadError message="Este elemento ya no está." onRetry={retry} />
  }
  return <LoadedForm {...props} page={data} item={item} />
}

interface LoadedFormProps extends ListItemFormProps {
  page: ListPage
  item?: ListItem
}

function LoadedForm({ list, page, item, onDone }: LoadedFormProps) {
  const { refresh } = useFleet()
  const [draft, setDraft] = useState(() => ({
    name: item?.name ?? '',
    address: item?.address ?? '',
    fuelKind: item?.fuelKind ?? 'liquid',
    separateAverage: item?.separateAverage ?? false,
    active: item?.active ?? true,
  }))
  const [submitted, setSubmitted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')
  const set = (change: Partial<typeof draft>) => setDraft({ ...draft, ...change })
  const error = !draft.name.trim() && 'Escribe el nombre'
  // Con permiso solo para borrar, los datos se ven pero no se cambian.
  const readOnly = item ? !page.canEdit : !page.canCreate

  const run = async (task: () => Promise<void>, message: string) => {
    setBusy(true)
    setFailure('')
    try {
      await task()
    } catch (reason) {
      setFailure(serverError(reason))
      setBusy(false)
      return
    }
    refresh()
    toast.success(message, { description: draft.name.trim() })
    onDone()
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (busy || readOnly || error) return
    void run(() => saveListItem(list, item?.id, draft), item ? 'Cambios guardados' : 'Agregado')
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-4 p-5">
        <fieldset disabled={readOnly} className="min-w-0 space-y-4">
          <Field label="Nombre" error={submitted && error}>
            {(control) => (
              <Input
                {...control}
                autoFocus={!item}
                value={draft.name}
                maxLength={120}
                autoComplete="off"
                onChange={(event) => set({ name: event.target.value })}
              />
            )}
          </Field>
          {page.hasAddress && (
            <Field label="Dirección (opcional)">
              {(control) => (
                <Input
                  {...control}
                  value={draft.address}
                  maxLength={200}
                  autoComplete="off"
                  onChange={(event) => set({ address: event.target.value })}
                />
              )}
            </Field>
          )}
          {page.fuelKinds.length > 0 && (
            <>
              <Field label="Tipo">
                {({ id }) => (
                  <Select
                    id={id}
                    value={draft.fuelKind}
                    options={page.fuelKinds}
                    disabled={readOnly}
                    onValueChange={(fuelKind) => set({ fuelKind })}
                  />
                )}
              </Field>
              <div>
                <Checkbox
                  checked={draft.separateAverage}
                  onChange={(separateAverage) => set({ separateAverage })}
                >
                  Consumo aparte
                </Checkbox>
                <p className="text-xs text-ink-secondary">
                  Para aditivos como AdBlue: no se mezcla con el consumo del combustible.
                </p>
              </div>
            </>
          )}
          {item && (
            <div>
              <Checkbox checked={draft.active} onChange={(active) => set({ active })}>
                Activo
              </Checkbox>
              <p className="text-xs text-ink-secondary">
                Si lo desmarcas, deja de salir en los formularios. Lo registrado se conserva.
              </p>
            </div>
          )}
        </fieldset>
        {item && page.canDelete && (
          <DeleteButton
            what="elemento"
            warning="Solo se puede borrar si no se ha usado."
            onDelete={() => void run(() => deleteListItem(list, item.id), 'Elemento eliminado')}
          />
        )}
        {failure && (
          <p role="alert" className="text-xs text-danger">
            {failure}
          </p>
        )}
      </div>
      {!readOnly && <FormFooter submit={item ? 'Guardar cambios' : 'Agregar'} busy={busy} />}
    </form>
  )
}
