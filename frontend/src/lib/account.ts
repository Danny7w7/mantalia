export interface AccountOption {
  id: string
  name: string
  isOwner: boolean
  /** Sin esto, le quitaron el acceso. */
  active: boolean
  current: boolean
}

export interface Account {
  name: string
  locale: string
  currency: string
  currencySymbol: string
  /** `1.000 COP`, `$ 1.000` o `COP 1.000`. */
  currencyDisplay: 'code_after' | 'symbol_before' | 'code_before'
  /** `1.234,56`, `1,234.56` o `1 234,56`. */
  numberFormat: 'dot_comma' | 'comma_dot' | 'space_comma'
  dateFormat: 'dd/mm/yyyy' | 'mm/dd/yyyy' | 'yyyy-mm-dd'
  /** Cero si la cuenta o su moneda no los usan. */
  moneyDecimals: number
  quantityDecimals: number
  timeZone: string
  distanceUnit: string
  /** Primer día de la semana en calendarios: 1 es lunes. */
  weekStartsOn: number
  /** Anticipación con la que un vencimiento se considera próximo. */
  alertWindowDays: number
  alertWindowDistance: number
  /** Mostrar los primeros pasos de una cuenta nueva. */
  onboarding: boolean
  /** Lo que el perfil deja abrir en el menú. */
  canReport: boolean
  canSeeMembers: boolean
  canAddMembers: boolean
  canEditMembers: boolean
  canDeleteMembers: boolean
  canSeeProfiles: boolean
  canFillChecklists: boolean
  /** Los formularios, no los que ya se llenaron. */
  canSeeChecklists: boolean
  isAdmin: boolean
  /** Las listas que el perfil deja abrir. */
  lists: { value: string; label: string }[]
  /** Las cuentas del usuario: entre ellas se puede cambiar. */
  accounts: AccountOption[]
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
  currencySymbol: '$',
  currencyDisplay: 'symbol_before',
  numberFormat: 'dot_comma',
  dateFormat: 'dd/mm/yyyy',
  moneyDecimals: 0,
  quantityDecimals: 3,
  timeZone: 'America/Bogota',
  distanceUnit: 'km',
  weekStartsOn: 1,
  alertWindowDays: 15,
  alertWindowDistance: 150,
  onboarding: false,
  canReport: true,
  canSeeMembers: true,
  canAddMembers: true,
  canEditMembers: true,
  canDeleteMembers: true,
  canSeeProfiles: true,
  canFillChecklists: true,
  canSeeChecklists: true,
  isAdmin: true,
  lists: [],
  accounts: [],
}

/** Los formatos se crean al importar sus módulos: llamar antes de importar la app. */
export const configureAccount = (values: Partial<Account>) => Object.assign(account, values)
