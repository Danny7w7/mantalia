import { describe, expect, it } from 'vitest'
import { missingAnswers, questionErrors, splitOptions, toggleOption } from '@/lib/checklist'
import type { Question } from '@/types/server'

const question = (change: Partial<Question>): Question => ({
  id: 'q1',
  label: 'Frenos',
  kind: 'radio',
  required: true,
  options: ['Bien', 'Regular', 'Mal'],
  ...change,
})

describe('checklists', () => {
  it('en opción única reemplaza y al tocarla otra vez la quita', () => {
    expect(toggleOption(question({}), ['Bien'], 'Mal')).toEqual(['Mal'])
    expect(toggleOption(question({}), ['Mal'], 'Mal')).toEqual([])
  })

  it('en casillas suma en el orden del formulario', () => {
    const boxes = question({ kind: 'checkbox' })
    expect(toggleOption(boxes, ['Mal'], 'Bien')).toEqual(['Bien', 'Mal'])
    expect(toggleOption(boxes, ['Bien', 'Mal'], 'Bien')).toEqual(['Mal'])
  })

  it('solo reclama las obligatorias sin responder', () => {
    const questions = [question({}), question({ id: 'q2', required: false })]
    expect(missingAnswers(questions, {}).map((q) => q.id)).toEqual(['q1'])
    expect(missingAnswers(questions, { q1: [' '] })).toHaveLength(1)
    expect(missingAnswers(questions, { q1: ['Bien'] })).toEqual([])
  })

  it('revisa las preguntas del formulario', () => {
    expect(splitOptions(' Bien \n\nMal\nBien')).toEqual(['Bien', 'Mal'])
    const questions = [
      question({}),
      question({ label: ' ' }),
      question({ options: [] }),
      question({ kind: 'text', options: [] }),
    ]
    expect(questionErrors(questions).map(Boolean)).toEqual([false, true, true, false])
  })
})
