import type { Permissions, Right } from '@/types/server'

export const RIGHTS: { key: Right; label: string }[] = [
  { key: 'view', label: 'Ver' },
  { key: 'create', label: 'Crear' },
  { key: 'edit', label: 'Editar' },
  { key: 'delete', label: 'Borrar' },
]

const NONE: Record<Right, boolean> = { view: false, create: false, edit: false, delete: false }

/** Crear, editar o borrar necesitan ver: se marca solo, y al quitarlo se quitan los demás. */
export function setRight(
  permissions: Permissions,
  module: string,
  right: Right,
  granted: boolean,
): Permissions {
  const current = permissions[module] ?? NONE
  const next =
    right === 'view' && !granted
      ? NONE
      : { ...current, view: granted || current.view, [right]: granted }
  return { ...permissions, [module]: next }
}
