import { Check, Copy, KeyRound, Plus, Power, Trash2 } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { DataTable } from '@/components/fleet/data-table'
import { EmptyState } from '@/components/fleet/empty-state'
import { LoadError } from '@/components/fleet/load-error'
import { Panel } from '@/components/fleet/panel'
import { StatusPill } from '@/components/fleet/status-pill'
import { Field } from '@/components/forms/field'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select } from '@/components/ui/select'
import { createApiKey, deleteApiKey, updateApiKey } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { serverError } from '@/lib/server-error'
import { dateSortValue } from '@/lib/sort'
import type { StatusTone } from '@/types/fleet'
import type { ApiKeyItem, ApiKeysPage, CreatedApiKey } from '@/types/server'

const EXPIRY_OPTIONS = [
  { value: 'never', label: 'Sin vencimiento' },
  { value: '30', label: '30 días' },
  { value: '90', label: '90 días' },
  { value: '365', label: '1 año' },
]

function statusOf(item: ApiKeyItem): { tone: StatusTone; label: string } {
  if (!item.active) return { tone: 'idle', label: 'Desactivada' }
  if (!item.memberActive) return { tone: 'warning', label: 'Usuario inactivo' }
  if (item.expired) return { tone: 'danger', label: 'Vencida' }
  return { tone: 'active', label: 'Activa' }
}

function KeyStatus({ item }: { item: ApiKeyItem }) {
  const { tone, label } = statusOf(item)
  return <StatusPill tone={tone}>{label}</StatusPill>
}

/** Claves Bearer para conectar scripts, CLI local y agentes (Claude Code / Antigravity) con /api/v1. */
export function ApiKeys() {
  const { data, error, retry } = useServerData<ApiKeysPage>('api-keys')
  const [creating, setCreating] = useState(false)
  const [name, setName] = useState('')
  const [memberId, setMemberId] = useState('')
  const [expiry, setExpiry] = useState('never')
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')
  const [created, setCreated] = useState<CreatedApiKey | null>(null)
  const [copied, setCopied] = useState<'token' | 'env' | null>(null)
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null)

  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />

  const defaultMember = data.members.find((m) => m.isMe)?.id ?? data.members[0]?.id ?? ''
  const selectedMember = memberId || defaultMember

  const copyText = async (text: string, which: 'token' | 'env') => {
    try {
      await navigator.clipboard.writeText(text)
      setCopied(which)
      toast.success(which === 'token' ? 'Clave copiada' : 'Bloque .env copiado')
      setTimeout(() => setCopied((prev) => (prev === which ? null : prev)), 2000)
    } catch {
      toast.error('No se pudo copiar al portapapeles')
    }
  }

  const handleCreate = async (event: FormEvent) => {
    event.preventDefault()
    const trimmed = name.trim()
    if (!trimmed) {
      setFailure('Escribe un nombre para identificar esta clave.')
      return
    }
    setBusy(true)
    setFailure('')
    try {
      const expiresInDays = expiry === 'never' ? null : Number(expiry)
      const result = await createApiKey({
        name: trimmed,
        memberId: selectedMember || undefined,
        expiresInDays,
      })
      setCreated(result)
      setName('')
      setExpiry('never')
      setCreating(false)
      toast.success('Clave API creada')
      retry()
    } catch (err) {
      setFailure(serverError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleToggle = async (item: ApiKeyItem) => {
    setBusy(true)
    try {
      await updateApiKey(item.id, item.name, !item.active)
      toast.success(item.active ? 'Clave desactivada' : 'Clave activada')
      retry()
    } catch (err) {
      toast.error(serverError(err))
    } finally {
      setBusy(false)
    }
  }

  const handleDelete = async (id: string) => {
    setBusy(true)
    try {
      await deleteApiKey(id)
      setConfirmDelete(null)
      toast.success('Clave eliminada')
      retry()
    } catch (err) {
      toast.error(serverError(err))
    } finally {
      setBusy(false)
    }
  }

  const envBlock = created
    ? `MANTALIA_API_URL=${data.baseUrl}\nMANTALIA_API_TOKEN=${created.token}`
    : ''

  return (
    <div className="space-y-5">
      {created && (
        <Panel
          title={`Clave creada: ${created.name}`}
          description="Cópiala ahora y guárdala en .local/api.env. Por seguridad, no volverá a mostrarse."
          actions={
            <Button variant="ghost" size="sm" onClick={() => setCreated(null)}>
              Cerrar
            </Button>
          }
          className="border-active/40"
        >
          <div className="space-y-3 border-t border-line p-5">
            <div className="flex flex-wrap items-center gap-2 rounded-lg border border-line bg-canvas px-3 py-2.5">
              <code className="min-w-0 flex-1 break-all font-mono text-xs tabular-nums text-ink">
                {created.token}
              </code>
              <Button
                size="sm"
                variant="outline"
                onClick={() => void copyText(created.token, 'token')}
              >
                {copied === 'token' ? <Check /> : <Copy />}
                {copied === 'token' ? 'Copiada' : 'Copiar clave'}
              </Button>
              <Button size="sm" variant="primary" onClick={() => void copyText(envBlock, 'env')}>
                {copied === 'env' ? <Check /> : <Copy />}
                Copiar para .local/api.env
              </Button>
            </div>
            <p className="text-xs text-ink-secondary">
              Envíala en el encabezado{' '}
              <code className="font-mono text-ink">Authorization: Bearer &lt;clave&gt;</code> contra{' '}
              <code className="font-mono text-ink">{data.baseUrl}/api/v1/</code>.
            </p>
          </div>
        </Panel>
      )}

      {creating && (
        <form onSubmit={(event) => void handleCreate(event)} noValidate>
          <Panel
            title="Nueva clave API"
            description="Hereda los mismos permisos y vehículos asignados del usuario que elijas."
          >
            <div className="grid items-end gap-4 border-t border-line p-5 sm:grid-cols-3">
              <Field label="Nombre" hint="Ej. Claude Code local, script de recaudo">
                {(control) => (
                  <Input
                    {...control}
                    value={name}
                    maxLength={100}
                    placeholder="Claude Code local"
                    autoFocus
                    onChange={(event) => setName(event.target.value)}
                  />
                )}
              </Field>
              <Field label="Usuario (permisos)">
                {(control) => (
                  <Select
                    id={control.id}
                    value={selectedMember}
                    onValueChange={setMemberId}
                    options={data.members.map((m) => ({
                      value: m.id,
                      label: `${m.name} · ${m.profileName}`,
                    }))}
                  />
                )}
              </Field>
              <Field label="Vencimiento">
                {(control) => (
                  <Select
                    id={control.id}
                    value={expiry}
                    onValueChange={setExpiry}
                    options={EXPIRY_OPTIONS}
                  />
                )}
              </Field>
            </div>
            {failure && (
              <p role="alert" className="px-5 pb-3 text-xs text-danger">
                {failure}
              </p>
            )}
            <div className="flex justify-end gap-2 border-t border-line px-5 py-3">
              <Button
                variant="ghost"
                onClick={() => {
                  setCreating(false)
                  setFailure('')
                }}
              >
                Cancelar
              </Button>
              <Button type="submit" variant="primary" disabled={busy}>
                {busy ? 'Creando…' : 'Crear clave'}
              </Button>
            </div>
          </Panel>
        </form>
      )}

      <Panel
        title="Claves API"
        description="Acceso programático a /api/v1/ con cabecera Authorization: Bearer. Cada clave respeta los permisos y auditoría de su usuario."
        actions={
          !creating && (
            <Button variant="primary" onClick={() => setCreating(true)}>
              <Plus /> Nueva clave API
            </Button>
          )
        }
      >
        {data.keys.length === 0 ? (
          <EmptyState
            icon={KeyRound}
            title="Aún no hay claves API"
            description="Crea una clave para conectar scripts locales, Claude Code o automatizaciones con Mantalia."
            className="border-t border-line"
          />
        ) : (
          <DataTable
            rows={data.keys}
            rowKey={(k) => k.id}
            columns={[
              {
                header: 'Nombre',
                sort: (k) => k.name,
                cell: (k) => (
                  <div>
                    <p className="font-medium text-ink">{k.name}</p>
                    <p className="font-mono text-xs tabular-nums text-ink-secondary">{k.prefix}…</p>
                  </div>
                ),
              },
              {
                header: 'Usuario',
                sort: (k) => k.memberName,
                cell: (k) => (
                  <div>
                    <p className="text-ink">{k.memberName}</p>
                    <p className="text-xs text-ink-secondary">{k.profileName}</p>
                  </div>
                ),
              },
              {
                header: 'Estado',
                sort: (k) => statusOf(k).label,
                cell: (k) => <KeyStatus item={k} />,
              },
              {
                header: 'Último uso',
                sort: (k) => dateSortValue(k.lastUsedAt),
                cell: (k) => (
                  <span className="tabular-nums text-ink-secondary">{k.lastUsedAt ?? 'Nunca'}</span>
                ),
              },
              {
                header: 'Vence',
                sort: (k) => dateSortValue(k.expiresAt),
                cell: (k) => (
                  <span className="tabular-nums text-ink-secondary">
                    {k.expiresAt ?? 'Sin vencimiento'}
                  </span>
                ),
              },
              {
                header: 'Acciones',
                align: 'right',
                cell: (k) => (
                  <div className="flex items-center justify-end gap-1">
                    <Button
                      size="sm"
                      variant="ghost"
                      disabled={busy}
                      title={k.active ? 'Desactivar clave' : 'Activar clave'}
                      onClick={() => void handleToggle(k)}
                    >
                      <Power />
                      {k.active ? 'Desactivar' : 'Activar'}
                    </Button>
                    {confirmDelete === k.id ? (
                      <>
                        <Button size="sm" variant="ghost" onClick={() => setConfirmDelete(null)}>
                          No
                        </Button>
                        <Button
                          size="sm"
                          className="text-danger"
                          disabled={busy}
                          onClick={() => void handleDelete(k.id)}
                        >
                          Sí, borrar
                        </Button>
                      </>
                    ) : (
                      <Button
                        size="sm"
                        variant="ghost"
                        className="text-danger hover:text-danger"
                        disabled={busy}
                        onClick={() => setConfirmDelete(k.id)}
                      >
                        <Trash2 />
                      </Button>
                    )}
                  </div>
                ),
              },
            ]}
            card={(k) => (
              <div className="space-y-2">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <p className="text-sm font-medium text-ink">{k.name}</p>
                    <p className="font-mono text-xs tabular-nums text-ink-secondary">
                      {k.prefix}… · {k.memberName} ({k.profileName})
                    </p>
                  </div>
                  <KeyStatus item={k} />
                </div>
                <p className="text-xs tabular-nums text-ink-secondary">
                  Último uso: {k.lastUsedAt ?? 'Nunca'} · Vence: {k.expiresAt ?? 'Sin vencimiento'}
                </p>
                <div className="flex flex-wrap gap-2 pt-1">
                  <Button size="sm" disabled={busy} onClick={() => void handleToggle(k)}>
                    <Power /> {k.active ? 'Desactivar' : 'Activar'}
                  </Button>
                  {confirmDelete === k.id ? (
                    <>
                      <Button size="sm" variant="ghost" onClick={() => setConfirmDelete(null)}>
                        Cancelar
                      </Button>
                      <Button
                        size="sm"
                        className="text-danger"
                        disabled={busy}
                        onClick={() => void handleDelete(k.id)}
                      >
                        Confirmar borrado
                      </Button>
                    </>
                  ) : (
                    <Button
                      size="sm"
                      variant="ghost"
                      className="text-danger hover:text-danger"
                      disabled={busy}
                      onClick={() => setConfirmDelete(k.id)}
                    >
                      <Trash2 /> Eliminar
                    </Button>
                  )}
                </div>
              </div>
            )}
          />
        )}
      </Panel>
    </div>
  )
}
