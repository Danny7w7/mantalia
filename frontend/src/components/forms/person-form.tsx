import { TriangleAlert } from 'lucide-react'
import { useState, type FormEvent } from 'react'
import { toast } from 'sonner'
import { EmptyState } from '@/components/fleet/empty-state'
import { LoadError } from '@/components/fleet/load-error'
import { DeleteButton } from '@/components/forms/delete-button'
import { FormFooter } from '@/components/forms/form-footer'
import { AccessFields, PersonalFields, type PersonErrors } from '@/components/forms/person-fields'
import { Skeleton } from '@/components/ui/skeleton'
import { deleteMember, OFFLINE, saveMember } from '@/data/api'
import { useServerData } from '@/hooks/use-server-data'
import { account } from '@/lib/account'
import { INVITATION_PROBLEM, newDriver, personDraft, personErrors } from '@/lib/person'
import { serverError } from '@/lib/server-error'
import { useFleet } from '@/store/fleet-store'
import type { Member, MemberForm, MembersPage, ProfileOption } from '@/types/server'

interface PersonFormProps {
  /** Sin él, agrega a alguien. */
  personId?: string
  /** Abre la parte de acceso y, si es alguien nuevo, propone invitarlo. */
  access?: boolean
  onDone: () => void
}

/** La ficha única de una persona, la abra Conductores o Usuarios. */
export function PersonForm(props: PersonFormProps) {
  return OFFLINE ? <LocalForm {...props} /> : <LoadedForm {...props} />
}

function LoadedForm(props: PersonFormProps) {
  const { data, error, retry } = useServerData<MembersPage>('members')
  if (error) return <LoadError message={error} onRetry={retry} />
  if (!data) return <Skeleton className="m-5 h-72" />
  const member = data.members.find((m) => m.id === props.personId)
  if (props.personId && !member?.manageable) {
    return (
      <EmptyState
        icon={TriangleAlert}
        title={member ? `No puedes cambiar a ${member.name}` : 'Esta persona ya no está'}
        description={
          member
            ? 'Tiene más permisos que tú. Pídeselo a un administrador.'
            : 'Alguien la borró de la cuenta.'
        }
      />
    )
  }
  return <ServerForm {...props} member={member} profiles={data.profiles} />
}

interface ServerFormProps extends PersonFormProps {
  member?: Member
  profiles: ProfileOption[]
}

function ServerForm({ member, profiles, access = false, onDone }: ServerFormProps) {
  const { refresh } = useFleet()
  const [draft, setDraft] = useState(() => personDraft(member, profiles, access))
  const [submitted, setSubmitted] = useState(false)
  const [busy, setBusy] = useState(false)
  const [failure, setFailure] = useState('')
  const set = (change: Partial<MemberForm>) => setDraft({ ...draft, ...change })
  const errors = personErrors(draft)
  const shown: PersonErrors = submitted ? errors : {}

  const run = async (task: () => Promise<void>) => {
    setBusy(true)
    setFailure('')
    try {
      await task()
    } catch (error) {
      setFailure(serverError(error))
      setBusy(false)
      return
    }
    refresh()
    onDone()
  }

  const save = async () => {
    const invitation = await saveMember(member?.id, draft)
    // Con otro perfil cambia lo que se puede ver en toda la app.
    if (member?.isMe && member.profileId !== draft.profileId) window.location.reload()
    const problem = INVITATION_PROBLEM[invitation]
    if (problem) {
      toast.warning('Se guardó, pero sin enviar el acceso', {
        description: problem,
        duration: 10_000,
      })
      return
    }
    const name = draft.name.trim()
    toast.success(member ? 'Datos guardados' : `${name} ya está en la lista`, {
      description:
        invitation === 'sent' ? `Enviamos el acceso a ${draft.email.trim()}` : member && name,
    })
  }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (!busy && !Object.values(errors).some(Boolean)) void run(save)
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="space-y-5 p-5">
        <PersonalFields draft={draft} set={set} errors={shown} member={member} />
        <AccessFields
          draft={draft}
          set={set}
          errors={shown}
          member={member}
          profiles={profiles}
          startOpen={access}
        />
        {member && !member.isOwner && !member.isMe && account.canDeleteMembers && (
          <DeleteButton
            what="persona"
            warning="Deja de entrar y sale de las listas. Sus registros se conservan."
            onDelete={() =>
              void run(async () => {
                await deleteMember(member.id)
                toast.success('Persona eliminada', { description: member.name })
              })
            }
          />
        )}
      </div>
      <FormFooter submit={member ? 'Guardar cambios' : 'Guardar'} busy={busy}>
        {failure && (
          <p role="alert" className="text-xs text-danger">
            {failure}
          </p>
        )}
      </FormFooter>
    </form>
  )
}

/** Sin servidor no hay usuarios: solo los datos del conductor. */
function LocalForm({ personId, onDone }: PersonFormProps) {
  const { data, dispatch } = useFleet()
  const known = data.drivers.find((d) => d.id === personId)
  const [draft, setDraft] = useState(() => ({ ...personDraft(undefined, [], false), ...known }))
  const [submitted, setSubmitted] = useState(false)
  const errors = { name: personErrors(draft).name }

  const submit = (event: FormEvent) => {
    event.preventDefault()
    setSubmitted(true)
    if (errors.name) return
    const { documentId, licenseCategory, licenseExpiresOn } = draft
    const base = newDriver(draft.name, draft.phone)
    const driver = { ...base, documentId, licenseCategory, licenseExpiresOn }
    dispatch({ type: 'driver/saved', driver: { ...driver, id: known?.id ?? base.id } })
    toast.success('Datos guardados', { description: base.name })
    onDone()
  }

  return (
    <form onSubmit={submit} noValidate>
      <div className="p-5">
        <PersonalFields
          draft={draft}
          set={(change) => setDraft({ ...draft, ...change })}
          errors={submitted ? errors : {}}
        />
      </div>
      <FormFooter submit="Guardar" />
    </form>
  )
}
