import { newId } from '@/lib/id'
import type { Driver } from '@/types/fleet'
import type { Invitation, Member, MemberForm, ProfileOption } from '@/types/server'

export const newDriver = (name: string, phone = ''): Driver => ({
  id: newId(),
  name: name.trim(),
  documentId: '',
  phone: phone.trim(),
  licenseCategory: '',
  licenseExpiresOn: null,
})

/** La ficha de `member` o, sin él, la de un conductor nuevo. */
export function personDraft(
  member: Member | undefined,
  profiles: ProfileOption[],
  invite: boolean,
): MemberForm {
  const granted = profiles.filter((p) => p.grantable)
  return {
    name: member?.name ?? '',
    documentId: member?.documentId ?? '',
    email: member?.email ?? '',
    phone: member?.phone ?? '',
    licenseNumber: member?.licenseNumber ?? '',
    licenseCategory: member?.licenseCategory ?? '',
    licenseExpiresOn: member?.licenseExpiresOn ?? null,
    profileId: member?.profileId ?? (granted.find((p) => p.driver) ?? granted[0])?.id ?? '',
    vehicles: member?.vehicles ?? [],
    active: member?.active ?? true,
    invite: !member && invite,
  }
}

/** Por qué el acceso no llegó, o nada si salió o no había que enviarlo. */
export const INVITATION_PROBLEM: Partial<Record<Invitation, string>> = {
  failed: 'El correo no salió. Inténtalo de nuevo con «Enviar acceso», en Usuarios.',
  off: 'Este servidor no tiene correo configurado, así que la invitación no le llega.',
}

const EMAIL = /^[^\s@]+@[^\s@.]+(\.[^\s@.]+)+$/

export function personErrors(draft: MemberForm) {
  const email = draft.email.trim()
  return {
    name: !draft.name.trim() && 'Escribe el nombre',
    email:
      email === ''
        ? draft.invite && 'Para enviar el acceso hace falta el correo'
        : !EMAIL.test(email) && 'El correo no es válido',
    profile: !draft.profileId && 'Elige un perfil',
  }
}
