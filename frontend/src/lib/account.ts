export interface Account {
  name: string
  locale: string
  currency: string
  showMoneyDecimals: boolean
  timeZone: string
  distanceUnit: string
  /** Primer día de la semana en calendarios: 1 es lunes. */
  weekStartsOn: number
  /** Anticipación con la que un vencimiento se considera próximo. */
  alertWindowDays: number
  /** Mostrar los primeros pasos de una cuenta nueva. */
  onboarding: boolean
  /** Lo que el perfil deja abrir en el menú. */
  canReport: boolean
  canSeeMembers: boolean
  canAddMembers: boolean
  canEditMembers: boolean
  canDeleteMembers: boolean
  canSeeProfiles: boolean
}

/**
 * Preferencias de la cuenta. Mantalia sirve a cualquier país, así que moneda,
 * idioma de los formatos y zona horaria salen de aquí y no del código. Estos
 * valores son los de las pruebas y los datos locales: con el servidor,
 * `main.tsx` los reemplaza antes de cargar la app.
 */
export const account: Account = {
  name: 'Flota de prueba',
  locale: 'es-CO',
  currency: 'COP',
  showMoneyDecimals: false,
  timeZone: 'America/Bogota',
  distanceUnit: 'km',
  weekStartsOn: 1,
  alertWindowDays: 15,
  onboarding: false,
  canReport: true,
  canSeeMembers: true,
  canAddMembers: true,
  canEditMembers: true,
  canDeleteMembers: true,
  canSeeProfiles: true,
}

/** Los formatos se crean al importar sus módulos: llamar antes de importar la app. */
export const configureAccount = (values: Partial<Account>) => Object.assign(account, values)
