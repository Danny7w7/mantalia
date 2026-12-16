import type { Answers, Question, QuestionKind } from '@/types/server'

/** Si la pregunta se responde eligiendo. */
export const hasOptions = (kind: QuestionKind) =>
  kind === 'radio' || kind === 'checkbox' || kind === 'select'

export const isAnswered = (question: Question, answers: Answers) =>
  (answers[question.id] ?? []).some((value) => value.trim())

/** Las obligatorias que faltan. */
export const missingAnswers = (questions: Question[], answers: Answers) =>
  questions.filter((q) => q.required && !isAnswered(q, answers))

/** Tocar una opción: en las casillas se suma o se quita; en las demás reemplaza o se quita. */
export function toggleOption(question: Question, current: string[], option: string): string[] {
  if (current.includes(option)) return current.filter((value) => value !== option)
  if (question.kind !== 'checkbox') return [option]
  // En el orden del formulario, no en el que se tocaron.
  return question.options.filter((value) => value === option || current.includes(value))
}

/** Las opciones que se escribieron, una por línea. */
export const splitOptions = (text: string) => [
  ...new Set(
    text
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean),
  ),
]

/** Qué le falta a cada pregunta de un formulario, en el mismo orden. */
export const questionErrors = (questions: Question[]) =>
  questions.map(
    (q) =>
      (!q.label.trim() && 'Escribe la pregunta') ||
      (hasOptions(q.kind) && q.options.length === 0 && 'Escribe al menos una opción'),
  )
