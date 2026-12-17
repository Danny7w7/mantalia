import { configureAccount, type Account } from '@/lib/account'
import { todayISO } from '@/lib/dates'
import type { FleetAction } from '@/store/fleet-reducer'
import type { FleetData } from '@/types/fleet'
import type {
  Checklist,
  ChecklistTemplateForm,
  CreatedApiKey,
  Invitation,
  ListItemForm,
  MemberForm,
  Person,
  ProfileForm,
  SettingsValues,
} from '@/types/server'

/** Con `npm run dev:local` no hay servidor: datos locales o de prueba, sin guardar. */
export const OFFLINE = import.meta.env.MODE === 'offline'

/** El servidor respondió con un error. `goto` es la página donde se resuelve. */
export class ApiError extends Error {
  constructor(
    message: string,
    readonly goto?: string,
  ) {
    super(message)
  }
}

async function request(path: string, init?: RequestInit): Promise<Response> {
  const response = await fetch(`/api/${path}`, { cache: 'no-store', ...init }).catch(() => {
    throw new ApiError('No hay conexión con el servidor.')
  })
  if (response.ok) return response
  const { error, goto } = await response.json().catch(() => ({}))
  throw new ApiError(error ?? 'El servidor no respondió. Inténtalo de nuevo.', goto)
}

/** Lo que no viene con la flota: el histórico, los informes, los usuarios y la configuración. */
export async function loadJson<T>(path: string): Promise<T> {
  if (OFFLINE) throw new ApiError('Esto necesita el servidor.')
  return (await (await request(path)).json()) as T
}

async function send(
  method: 'POST' | 'PUT' | 'DELETE',
  path: string,
  body?: unknown,
): Promise<Response> {
  return request(path, {
    method,
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
}

/** Sin `id` agrega a alguien. Responde cómo salió el correo con el acceso. */
export async function saveMember(id: string | undefined, form: MemberForm): Promise<Invitation> {
  const response = id
    ? await send('PUT', `members/${id}`, form)
    : await send('POST', 'members', form)
  return ((await response.json()) as { invitation: Invitation }).invitation
}

export async function inviteMember(id: string): Promise<Invitation> {
  const response = await send('POST', `members/${id}/invite`)
  return ((await response.json()) as { invitation: Invitation }).invitation
}

export async function deleteMember(id: string): Promise<void> {
  await request(`members/${id}`, { method: 'DELETE' })
}

export async function saveProfile(id: string | undefined, form: ProfileForm): Promise<void> {
  if (id) await send('PUT', `profiles/${id}`, form)
  else await send('POST', 'profiles', form)
}

export async function deleteProfile(id: string): Promise<void> {
  await request(`profiles/${id}`, { method: 'DELETE' })
}

export async function saveListItem(
  list: string,
  id: string | undefined,
  form: ListItemForm,
): Promise<void> {
  if (id) await send('PUT', `lists/${list}/${id}`, form)
  else await send('POST', `lists/${list}`, form)
}

export async function deleteListItem(list: string, id: string): Promise<void> {
  await request(`lists/${list}/${id}`, { method: 'DELETE' })
}

export async function saveChecklistForm(
  id: string | undefined,
  form: ChecklistTemplateForm,
): Promise<void> {
  if (id) await send('PUT', `checklist-forms/${id}`, form)
  else await send('POST', 'checklist-forms', form)
}

export async function deleteChecklistForm(id: string): Promise<void> {
  await request(`checklist-forms/${id}`, { method: 'DELETE' })
}

/**
 * No pasa por la cola: el formulario espera la respuesta, para no perder lo que se
 * respondió si falla la señal.
 */
export async function saveChecklist(checklist: Checklist): Promise<void> {
  await send('POST', 'fleet/actions', [{ type: 'checklist/saved', checklist }])
}

export async function deleteChecklist(checklistId: string): Promise<void> {
  await send('POST', 'fleet/actions', [{ type: 'checklist/removed', checklistId }])
}

export async function deleteEntry(id: string): Promise<void> {
  await request(`entries/${id}`, { method: 'DELETE' })
}

/** Crea otra cuenta y deja la sesión en ella. */
export async function createAccount(name: string, country: string): Promise<void> {
  await send('POST', 'accounts', { name, country })
}

export async function saveSettings(values: SettingsValues): Promise<void> {
  await send('PUT', 'settings', values)
}

export async function saveMe(person: Person): Promise<void> {
  await send('PUT', 'me', person)
}

export async function changePassword(current: string, password: string): Promise<void> {
  await send('PUT', 'me/password', { current, password })
}

/** Borra el usuario y las cuentas de las que es dueño. */
export async function deleteMe(password: string): Promise<void> {
  await send('DELETE', 'me', { password })
}

/** Lo demás de la app depende de la cuenta: se vuelve a cargar desde el servidor. */
export function switchAccount(id: string) {
  const form = document.createElement('form')
  form.method = 'post'
  form.action = `/accounts/${id}/switch`
  document.body.append(form)
  form.submit()
}

export async function dismissOnboarding(): Promise<void> {
  await request('onboarding/dismiss', { method: 'POST' })
}

let accountLoaded = OFFLINE

export async function loadAccount(): Promise<void> {
  if (OFFLINE) return
  const response = await request('account')
  configureAccount((await response.json()) as Partial<Account>)
  accountLoaded = true
}

export async function loadFleet(): Promise<FleetData> {
  if (OFFLINE) {
    const { loadLocalFleet } = await import('@/data/local')
    const { buildSeed } = await import('@/data/seed')
    return (await loadLocalFleet()) ?? buildSeed(todayISO())
  }
  // Sin la cuenta, los montos saldrían con otra moneda.
  if (!accountLoaded) throw new ApiError('No se pudo cargar la cuenta.')
  const response = await request('fleet')
  return (await response.json()) as FleetData
}

/** El servidor guarda todas las acciones o ninguna. */
export async function saveActions(actions: FleetAction[]): Promise<void> {
  if (OFFLINE) return
  await request('fleet/actions', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(actions),
  })
}

/** De a uno: varias fotos juntas pasarían el tamaño que admite un envío. */
export async function uploadFiles(entryId: string, files: File[]): Promise<void> {
  for (const file of files) {
    const body = new FormData()
    body.append('files', file)
    await request(`entries/${entryId}/attachments`, { method: 'POST', body })
  }
}

export async function deleteFile(id: string): Promise<void> {
  await request(`attachments/${id}`, { method: 'DELETE' })
}

export async function createApiKey(body: {
  name: string
  memberId?: string
  expiresInDays?: number | null
}): Promise<CreatedApiKey> {
  const response = await send('POST', 'api-keys', body)
  return (await response.json()) as CreatedApiKey
}

export async function updateApiKey(id: string, name: string, active: boolean): Promise<void> {
  await send('PUT', `api-keys/${id}`, { name, active })
}

export async function deleteApiKey(id: string): Promise<void> {
  await request(`api-keys/${id}`, { method: 'DELETE' })
}
