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
  cards: { label: string; value: string; hint: string }[]
  split: { label: string; value: string; pct: number; pctText: string; slot: number }[]
  charts: ReportChart[]
  tables: ReportTable[]
  note: string
}
