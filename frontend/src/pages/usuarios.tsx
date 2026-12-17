import { ChevronRight, Mail, Pencil, Plus, UserPlus } from 'lucide-react'
import { useState } from 'react'
import { Navigate, useNavigate, useParams } from 'react-router'
import { toast } from 'sonner'
import { DataTable } from '@/components/fleet/data-table'
import { FilterChips } from '@/components/fleet/filter-chips'
import { LoadError } from '@/components/fleet/load-error'
import { NoResults } from '@/components/fleet/no-results'
import { Panel } from '@/components/fleet/panel'
import { Identity, License } from '@/components/fleet/person-cells'
import { StatusPill } from '@/components/fleet/status-pill'
import { PageSkeleton } from '@/components/layout/page-skeleton'
import { Button } from '@/components/ui/button'
import { inviteMember } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { account } from '@/lib/account'
import { matchesQuery } from '@/lib/fleet'
import { formatNumber, plural } from '@/lib/format'
import { INVITATION_PROBLEM } from '@/lib/person'
import { serverError } from '@/lib/server-error'
import { useFleet } from '@/store/fleet-store'
import { useUi } from '@/store/ui-store'
import type { Member, MembersPage, Profile, ProfilesPage } from '@/types/server'

const ACCESS = {
  yes: { tone: 'active', label: 'Con acceso' },
  pending: { tone: 'warning', label: 'Invitación pendiente' },
  no: { tone: 'idle', label: 'Sin acceso' },
} as const

const join = (...parts: string[]) => parts.filter(Boolean).join(' · ')

function Badge({ children }: { children: string }) {
  return (
    <span className="shrink-0 rounded-full border border-line px-2 py-0.5 text-[11px] font-medium text-ink-secondary">
      {children}
    </span>
  )
}

const accessOf = (member: Member) =>
  member.active ? ACCESS[member.access] : ({ tone: 'idle', label: 'Inactivo' } as const)

function Access({ member }: { member: Member }) {
  const { tone, label } = accessOf(member)
  return <StatusPill tone={tone}>{label}</StatusPill>
}

const canEdit = (member: Member) => account.canEditMembers && member.manageable

function Actions({ member }: { member: Member }) {
  const { refresh } = useFleet()
  const { openModal } = useUi()
  const [busy, setBusy] = useState(false)
  if (!canEdit(member)) return null

  const invite = async () => {
    setBusy(true)
    try {
      const problem = INVITATION_PROBLEM[await inviteMember(member.id)]
      if (problem) toast.error('No se envió el acceso', { description: problem })
      else toast.success('Acceso enviado', { description: member.email })
      refresh()
    } catch (error) {
      toast.error('No se envió el acceso', { description: serverError(error) })
    }
    setBusy(false)
  }

  return (
    <div className="flex justify-end gap-1" onClick={(event) => event.stopPropagation()}>
      {member.access !== 'yes' && member.email && member.active && (
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          aria-label={`Enviar acceso a ${member.name}`}
          onClick={() => void invite()}
        >
          <Mail /> {member.access === 'pending' ? 'Reenviar' : 'Enviar acceso'}
        </Button>
      )}
      <Button
        size="sm"
        variant="ghost"
        aria-label={`Editar a ${member.name}`}
        onClick={() => openModal({ kind: 'person', personId: member.id, access: true })}
      >
        <Pencil /> Editar
      </Button>
    </div>
  )
}

function Members() {
  const { data: fleet, today } = useFleet()
  const { query, openModal } = useUi()
  const { data, error, retry } = useServerData<MembersPage>('members')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />

  const rows = data.members.filter((m) => matchesQuery(query, m.email, m.name))
  const entering = data.members.filter((m) => m.active && m.access === 'yes').length
  const plates = new Map(
    [...fleet.vehicles, ...fleet.inactiveVehicles].map((v) => [v.id, v.plate] as const),
  )
  const profileOf = (m: Member) => data.profiles.find((p) => p.id === m.profileId)
  const vehiclesOf = (m: Member) => {
    if (!profileOf(m)?.assigned) return 'Todos'
    const own = m.vehicles.flatMap((id) => plates.get(id) ?? [])
    if (own.length === 0) return 'Ninguno'
    const shown = own.slice(0, 2).join(', ')
    return own.length > 2 ? `${shown} y ${own.length - 2} más` : shown
  }
  const identity = (m: Member) => (
    <Identity name={m.name} detail={join(m.email, m.phone) || 'Sin correo'}>
      {m.isOwner && <Badge>Dueño</Badge>}
      {m.isMe && <Badge>Tú</Badge>}
    </Identity>
  )

  return (
    <Panel
      title="Usuarios"
      description={`${plural(data.members.length, 'persona', 'personas')} · ${formatNumber(entering)} con acceso`}
      actions={
        account.canAddMembers && (
          <Button onClick={() => openModal({ kind: 'person', access: true })}>
            <UserPlus /> Nuevo usuario
          </Button>
        )
      }
    >
      {rows.length === 0 ? (
        <NoResults description="Se busca por nombre o por correo." />
      ) : (
        <DataTable
          wide
          rows={rows}
          rowKey={(m) => m.id}
          columns={[
            { header: 'Usuario', sort: (m) => m.name, cell: identity },
            { header: 'Perfil', sort: (m) => profileOf(m)?.name, cell: (m) => profileOf(m)?.name },
            { header: 'Vehículos', sort: vehiclesOf, cell: vehiclesOf },
            {
              header: 'Licencia',
              sort: (m) => m.licenseExpiresOn,
              cell: (m) => (m.licenseExpiresOn ? <License person={m} today={today} /> : '—'),
            },
            {
              header: 'Acceso',
              sort: (m) => accessOf(m).label,
              cell: (m) => <Access member={m} />,
            },
            { header: 'Acciones', align: 'right', cell: (m) => <Actions member={m} /> },
          ]}
          card={(m) => (
            <>
              {identity(m)}
              <p className="mt-3 text-xs text-ink-secondary">
                {join(profileOf(m)?.name ?? '', `Vehículos: ${vehiclesOf(m)}`)}
              </p>
              {m.licenseExpiresOn && (
                <div className="mt-2 flex items-start gap-2 text-xs leading-6 text-ink-secondary">
                  Licencia
                  <License person={m} today={today} />
                </div>
              )}
              <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
                <Access member={m} />
                <Actions member={m} />
              </div>
            </>
          )}
        />
      )}
    </Panel>
  )
}

const scopeOf = (profile: Profile) =>
  join(
    profile.vehicleScope === 'all' ? 'Todos los vehículos' : 'Vehículos asignados',
    profile.dataScope === 'all' ? 'Todos los registros' : 'Solo sus registros',
  )

function Profiles() {
  const { query, openModal } = useUi()
  const { data, error, retry } = useServerData<ProfilesPage>('profiles')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <PageSkeleton />
  const rows = data.profiles.filter((p) => matchesQuery(query, undefined, p.name))
  return (
    <Panel
      title="Perfiles de acceso"
      description="Qué puede ver y hacer cada usuario."
      actions={
        data.canCreate && (
          <Button onClick={() => openModal({ kind: 'profile' })}>
            <Plus /> Nuevo perfil
          </Button>
        )
      }
    >
      {rows.length === 0 ? (
        <NoResults description="Se busca por el nombre del perfil." />
      ) : (
        <ul>
          {rows.map((profile) => (
            <li key={profile.id} className="border-t border-line">
              <button
                type="button"
                onClick={() => openModal({ kind: 'profile', profileId: profile.id })}
                className="flex w-full items-center gap-3 px-5 py-3 text-left transition-colors hover:bg-elevated"
              >
                <span className="min-w-0 flex-1">
                  <span className="flex items-center gap-2 text-sm font-medium text-ink">
                    {profile.name}
                    {profile.systemKey && <Badge>Del sistema</Badge>}
                  </span>
                  <span className="mt-0.5 block text-xs text-ink-secondary">
                    {profile.systemKey ? profile.description : scopeOf(profile)}
                  </span>
                </span>
                <span className="shrink-0 text-xs tabular-nums text-ink-secondary">
                  {plural(profile.members, 'usuario', 'usuarios')}
                </span>
                <ChevronRight className="size-4 shrink-0 text-ink-secondary" aria-hidden="true" />
              </button>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  )
}

/** Quién entra a la cuenta y qué puede hacer. */
export function Usuarios() {
  const { tab } = useParams()
  const navigate = useNavigate()
  const tabs = [
    ...(account.canSeeMembers ? [{ value: '/usuarios', label: 'Usuarios' }] : []),
    ...(account.canSeeProfiles
      ? [{ value: '/usuarios/perfiles', label: 'Perfiles de acceso' }]
      : []),
  ]
  const path = tab ? `/usuarios/${tab}` : '/usuarios'
  if (!tabs.some((t) => t.value === path)) return <Navigate to={tabs[0]?.value ?? '/'} replace />
  return (
    <div className="space-y-5">
      {tabs.length > 1 && (
        <FilterChips
          label="Sección"
          value={path}
          options={tabs}
          onChange={(value) => void navigate(value)}
        />
      )}
      {tab ? <Profiles /> : <Members />}
    </div>
  )
}
