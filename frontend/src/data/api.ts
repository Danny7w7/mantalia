import { configureAccount, type Account } from '@/lib/account'
import { todayISO } from '@/lib/dates'
import type { FleetAction } from '@/store/fleet-reducer'
import type { FleetData } from '@/types/fleet'
import type { Invitation, MemberForm, ProfileForm } from '@/types/server'

/** Con `npm run dev:local` no hay servidor: datos locales o de prueba, sin guardar. */
export const OFFLINE = import.meta.env.MODE === 'local'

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

/** Lo que no viene con la flota: el histórico, los informes y los usuarios. */
export async function loadJson<T>(path: string): Promise<T> {
  if (OFFLINE) throw new ApiError('Esto necesita el servidor.')
  return (await (await request(path)).json()) as T
}

async function send(method: 'POST' | 'PUT', path: string, body?: unknown): Promise<Response> {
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

export async function uploadFiles(entryId: string, files: File[]): Promise<void> {
  const body = new FormData()
  for (const file of files) body.append('files', file)
  await request(`entries/${entryId}/attachments`, { method: 'POST', body })
}

export async function deleteFile(id: string): Promise<void> {
  await request(`attachments/${id}`, { method: 'DELETE' })
}
