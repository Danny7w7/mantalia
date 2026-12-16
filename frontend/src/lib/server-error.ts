import { ApiError } from '@/data/api'

/** El mensaje de un fallo al guardar. Si la sesión terminó, lleva a la página de entrar. */
export function serverError(error: unknown): string {
  if (error instanceof ApiError && error.goto) window.location.assign(error.goto)
  return error instanceof Error ? error.message : 'No se pudo guardar. Inténtalo de nuevo.'
}
