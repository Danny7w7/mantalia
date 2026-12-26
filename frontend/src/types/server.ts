import type { ISODate } from '@/types/fleet'

/** Respuestas que el servidor ya manda con los formatos de la cuenta. */

export interface Option {
  value: string
  label: string
}

export type EntryKind =
  'refuel' | 'expense' | 'service' | 'income' | 'route' | 'checklist' | 'reading'

/** Lo que rindió el tanque entre dos repostajes. */
export interface RefuelInsight {
  distance: string
  days: string
  consumption: string
  costPerDistance: string
  perLabel: string
  trendText: string
  trendClass: 'good' | 'bad' | 'neutral'
}

/** Un registro del histórico. Los textos vacíos no aplican. */
export interface HistoryItem {
  id: string
  vehicleId: string
  vehicle: string
  kind: EntryKind
  kindLabel: string
  title: string
  amount: string
  amountClass: 'pos' | 'neg' | 'muted' | ''
  odometer: string
  date: string
  subtitle: string
  badge: string
  detail: string
  insight: RefuelInsight | null
  note: string
  attachments: number
}

interface EntryRow {
  label: string
  value: string
}

/** Un registro de cualquier tipo, también de un vehículo inactivo. */
export interface EntryView {
  id: string
  kind: EntryKind
  title: string
  amount: string
  amountClass: HistoryItem['amountClass']
  /** Los datos generales van primero y sin título. */
  sections: { title: string; rows: EntryRow[] }[]
  answers: { question: string; answer: string; changed: boolean }[]
  insight: RefuelInsight | null
  note: string
  files: { id: string; name: string }[]
  /** Por qué no se puede corregir. */
  locked: string
  canEdit: boolean
  canDelete: boolean
  canAttach: boolean
}

export interface HistoryMonth {
  title: string
  cost: string
  distance: string
  balance: string
  balanceClass: 'pos' | 'neg'
  profit: string
  comparison: string
  comparisonClass: 'good' | 'bad' | 'neutral'
  items: HistoryItem[]
}

export interface HistoryPage {
  kinds: Option[]
  groups: HistoryMonth[]
  hasMore: boolean
}

interface ReportCell {
  text: string
  num: boolean
  /** Posición al ordenar, si el texto no basta para saberla. */
  sort?: number
}

export interface ReportTable {
  title: string
  headers: ReportCell[]
  rows: ReportCell[][]
}

export interface ReportSeries {
  name: string
  /** Posición fija en la paleta: un mismo dato lleva siempre el mismo color. */
  slot: number
  data: (number | null)[]
  line: boolean
}

export interface ReportChart {
  id: string
  title: string
  subtitle: string
  data: {
    kind: 'bar' | 'hbar' | 'line'
    stacked: boolean
    money: boolean
    unit: string
    labels: string[]
    /** Fecha de cada punto en las de línea; vacío en las demás. */
    dates: string[]
    series: ReportSeries[]
  }
  /** Los mismos datos: una fila por etiqueta y una columna por serie. */
  table: ReportTable
}

export interface Report {
  tabs: Option[]
  presets: Option[]
  from: string
  to: string
  periodLabel: string
  members: Option[]
  reasons: Option[]
  places: Option[]
  canGroup: boolean
  /** En el periodo se compró algún vehículo. */
  hasPurchases: boolean
  cards: { label: string; value: string; hint: string }[]
  split: { label: string; value: string; pct: number; pctText: string; slot: number }[]
  charts: ReportChart[]
  tables: ReportTable[]
  note: string
}

/** Cómo salió el correo con el acceso. `off`: el servidor no tiene correo configurado. */
export type Invitation = 'none' | 'sent' | 'failed' | 'off'

/** Lo que se guarda de la ficha de una persona. */
export interface MemberForm {
  name: string
  documentId: string
  email: string
  phone: string
  licenseNumber: string
  licenseCategory: string
  licenseExpiresOn: ISODate | null
  profileId: string
  vehicles: string[]
  active: boolean
  invite: boolean
}

export interface Member extends Omit<MemberForm, 'invite'> {
  id: string
  /** `pending`: tiene una invitación sin aceptar. `no`: es solo conductor. */
  access: 'yes' | 'pending' | 'no'
  isOwner: boolean
  isMe: boolean
  /** Nadie cambia a quien tiene más permisos que él. */
  manageable: boolean
}

export interface ProfileOption {
  id: string
  name: string
  description: string
  /** Solo ve los vehículos que se le asignan. */
  assigned: boolean
  /** El que lleva un conductor nuevo. */
  driver: boolean
  grantable: boolean
}

export interface MembersPage {
  members: Member[]
  profiles: ProfileOption[]
}

export type Right = 'view' | 'create' | 'edit' | 'delete'
/** Por módulo. El que falta no tiene ningún permiso. */
export type Permissions = Record<string, Record<Right, boolean>>

export interface ProfileForm {
  name: string
  vehicleScope: 'all' | 'assigned'
  dataScope: 'all' | 'own'
  permissions: Permissions
}

export interface Profile extends ProfileForm {
  id: string
  description: string
  /** Los del sistema no se cambian ni se borran. */
  systemKey: 'admin' | 'manager' | 'driver' | null
  members: number
  mine: boolean
  canEdit: boolean
  canDelete: boolean
}

export interface ProfilesPage {
  groups: { title: string; modules: { key: string; label: string; viewOnly: boolean }[] }[]
  profiles: Profile[]
  canCreate: boolean
}

/** Los datos de quien entró. */
export interface Person {
  name: string
  /** Con el que entra. */
  email: string
  phone: string
  licenseNumber: string
  licenseCategory: string
  licenseExpiresOn: ISODate | null
}

export interface MePage {
  person: Person
  /** Las cuentas de las que es dueño: se borran con él. */
  owned: string[]
}

export interface SettingsValues {
  name: string
  country: string
  currency: string
  timeZone: string
  volumeUnit: string
  gasUnit: string
  consumptionUnit: string
  averageDisplay: string
  advanceDistance: number
  advanceDays: number
  dateFormat: string
  numberFormat: string
  currencyDisplay: string
  showMoneyDecimals: boolean
  threeDecimalVolume: boolean
}

export interface SettingsPage {
  values: SettingsValues
  countries: { code: string; name: string; currency: string; timeZone: string }[]
  timeZones: string[]
  volumeUnits: Option[]
  gasUnits: Option[]
  consumptionUnits: Option[]
  dateFormats: Option[]
  numberFormats: Option[]
  currencyDisplays: Option[]
}

export interface ListItemForm {
  name: string
  address: string
  fuelKind: string
  /** Un aditivo: su consumo no se mezcla con el del combustible. */
  separateAverage: boolean
  active: boolean
}

export interface ListItem extends ListItemForm {
  id: string
}

export interface ListPage {
  title: string
  description: string
  hasAddress: boolean
  /** Solo en la de combustibles. */
  fuelKinds: Option[]
  items: ListItem[]
  canCreate: boolean
  canEdit: boolean
  canDelete: boolean
}

export type QuestionKind = 'radio' | 'checkbox' | 'select' | 'text' | 'textarea'

/** Una pregunta de un checklist. */
export interface Question {
  id: string
  label: string
  kind: QuestionKind
  required: boolean
  /** Solo si se responde eligiendo. */
  options: string[]
}

/** Respuestas por pregunta: varias solo en las casillas. */
export type Answers = Record<string, string[]>

export interface ChecklistTemplateForm {
  title: string
  description: string
  questions: Question[]
  active: boolean
}

/** El formulario con el que se llenan los checklists. */
export interface ChecklistTemplate extends ChecklistTemplateForm {
  id: string
  /** Cuántos se han llenado con él. */
  uses: number
}

export interface ChecklistTemplatesPage {
  kinds: { value: QuestionKind; label: string }[]
  forms: ChecklistTemplate[]
  canCreate: boolean
  canEdit: boolean
  canDelete: boolean
}

/** Un checklist lleno. */
export interface Checklist {
  id: string
  vehicleId: string
  /** `null` si el formulario ya no existe. */
  formId: string | null
  doneOn: ISODate
  /** `HH:MM`. */
  time: string | null
  odometer: number | null
  driverId: string | null
  note: string | null
  answers: Answers
}

export interface ChecklistPage {
  checklist: Checklist
  title: string
  vehicle: string
  driver: string
  /** Las que tenía el formulario al llenarlo. */
  questions: Question[]
  /** Las que tienen una respuesta distinta a la del checklist anterior. */
  changed: string[]
  canEdit: boolean
  canDelete: boolean
}

export interface StoredFile {
  id: string
  entryId: string
  name: string
  kind: string
  vehicle: string
  date: string
  size: string
  sizeBytes: number
}

export interface FilesPage {
  used: string
  quota: string
  /** De 0 a 1. */
  usedRatio: number
  usage: { label: string; files: number; size: string }[]
  files: StoredFile[]
}

export interface AccountChange {
  id: number
  when: string
  who: string
  action: 'INSERT' | 'UPDATE' | 'DELETE'
  what: string
  detail: string
  /** En una edición, lo que cambió. Sin valores si es muy largo para mostrarlo. */
  fields: { field: string; before: string | null; after: string | null }[]
}

export interface ApiKeyItem {
  id: string
  name: string
  prefix: string
  memberId: string
  memberName: string
  profileName: string
  memberActive: boolean
  active: boolean
  expired: boolean
  createdAt: string
  lastUsedAt: string | null
  expiresAt: string | null
}

export interface ApiKeyMemberOption {
  id: string
  name: string
  profileName: string
  isMe: boolean
}

export interface ApiKeysPage {
  keys: ApiKeyItem[]
  members: ApiKeyMemberOption[]
  baseUrl: string
}

export interface CreatedApiKey {
  id: string
  name: string
  prefix: string
  token: string
}
