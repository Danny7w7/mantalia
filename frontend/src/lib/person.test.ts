import { describe, expect, it } from 'vitest'
import { setRight } from '@/lib/permissions'
import { personDraft, personErrors } from '@/lib/person'
import type { ProfileOption } from '@/types/server'

const profile = (id: string, change: Partial<ProfileOption> = {}): ProfileOption => ({
  id,
  name: id,
  description: '',
  assigned: false,
  driver: false,
  grantable: true,
  ...change,
})

describe('la ficha de una persona', () => {
  it('empieza como conductor', () => {
    const profiles = [profile('admin'), profile('conductor', { driver: true })]
    expect(personDraft(undefined, profiles, false).profileId).toBe('conductor')
  })

  it('no propone un perfil que no se puede dar', () => {
    const profiles = [profile('conductor', { driver: true, grantable: false }), profile('otro')]
    expect(personDraft(undefined, profiles, false).profileId).toBe('otro')
    expect(personErrors(personDraft(undefined, [], false)).profile).toBeTruthy()
  })

  it('pide el correo solo para enviar el acceso', () => {
    const draft = { ...personDraft(undefined, [profile('p')], false), name: 'Ana' }
    expect(personErrors(draft).email).toBeFalsy()
    expect(personErrors({ ...draft, invite: true }).email).toBeTruthy()
    expect(personErrors({ ...draft, email: 'ana@' }).email).toBeTruthy()
    expect(personErrors({ ...draft, email: ' ana@correo.com.co ', invite: true }).email).toBeFalsy()
  })
})

describe('los permisos de un perfil', () => {
  const all = { view: true, create: true, edit: true, delete: true }

  it('marca ver con cualquier otro', () => {
    expect(setRight({}, 'expense', 'create', true)).toEqual({
      expense: { view: true, create: true, edit: false, delete: false },
    })
  })

  it('al quitar ver quita los demás, y solo en ese módulo', () => {
    const next = setRight({ expense: all, refuel: all }, 'expense', 'view', false)
    expect(Object.values(next.expense ?? {})).toEqual([false, false, false, false])
    expect(next.refuel).toEqual(all)
  })

  it('quitar otro deja ver', () => {
    expect(setRight({ expense: all }, 'expense', 'delete', false).expense).toEqual({
      ...all,
      delete: false,
    })
  })
})
