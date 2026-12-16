import { account, type Account } from '@/lib/account'

type NumberSettings = Pick<Account, 'locale' | 'numberFormat'>
type MoneySettings = NumberSettings &
  Pick<Account, 'currency' | 'currencySymbol' | 'currencyDisplay' | 'moneyDecimals'>

const SEPARATORS = {
  dot_comma: { group: '.', decimal: ',' },
  comma_dot: { group: ',', decimal: '.' },
  space_comma: { group: '\u202f', decimal: ',' },
}
/** Los de la cuenta, para leer lo que se escribe en un campo. */
export const { group: GROUP, decimal: DECIMAL } = SEPARATORS[account.numberFormat]

/** `Intl` redondea y agrupa; los separadores son los que eligió la cuenta. */
export function numberFormatter(
  options: Intl.NumberFormatOptions,
  { locale, numberFormat }: NumberSettings = account,
): (value: number) => string {
  const format = new Intl.NumberFormat(locale, { useGrouping: 'always', ...options })
  const separators = SEPARATORS[numberFormat]
  return (value) =>
    format
      .formatToParts(value)
      .map(({ type, value: text }) =>
        type === 'group' || type === 'decimal' ? separators[type] : text,
      )
      .join('')
}

export function moneyFormatter(settings: MoneySettings = account): (value: number) => string {
  const { currency, currencySymbol, currencyDisplay, moneyDecimals } = settings
  const format = numberFormatter(
    { minimumFractionDigits: moneyDecimals, maximumFractionDigits: moneyDecimals },
    settings,
  )
  return (value) => {
    const amount = format(Math.abs(value))
    const sign = value < 0 && /[1-9]/.test(amount) ? '-' : ''
    if (currencyDisplay === 'code_after') return `${sign}${amount}\u00a0${currency}`
    const prefix = currencyDisplay === 'symbol_before' ? currencySymbol : currency
    return `${sign}${prefix}\u00a0${amount}`
  }
}

const integer = numberFormatter({ maximumFractionDigits: 0 })
const tenths = numberFormatter({ maximumFractionDigits: 1 })
const compact = numberFormatter({ notation: 'compact', maximumFractionDigits: 1 })

export const formatMoney = moneyFormatter()
/** En ejes y celdas angostas va siempre con el símbolo: el código no cabe. */
export const formatMoneyCompact = (value: number) =>
  `${value < 0 ? '-' : ''}${account.currencySymbol}\u00a0${compact(Math.abs(value))}`
export const formatNumber = integer
export const formatQuantity = numberFormatter({ maximumFractionDigits: account.quantityDecimals })
/** Sin redondear lo que se escribió en un campo. */
export const formatTyped = numberFormatter({ maximumFractionDigits: 3 })
/** En la unidad del vehículo. Un horómetro también lleva décimas. */
export const formatDistance = (value: number, unit: string) =>
  `${(unit === 'h' ? tenths : integer)(value)} ${unit}`
export const formatPercent = (ratio: number) => `${Math.round(ratio * 100)}%`

export function plural(count: number, one: string, many: string): string {
  return `${formatNumber(count)} ${count === 1 ? one : many}`
}

export function initials(name: string): string {
  const words = name.trim().split(/\s+/)
  return `${words[0]?.[0] ?? ''}${words[1]?.[0] ?? ''}`.toUpperCase()
}

/** Sin tildes, espacios ni guiones, para buscar `klm482` y encontrar `KLM-482`. */
export function normalize(text: string): string {
  return text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[\s-]/g, '')
}
