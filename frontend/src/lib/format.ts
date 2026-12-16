import { account } from '@/lib/account'

const money = new Intl.NumberFormat(account.locale, {
  style: 'currency',
  currency: account.currency,
  minimumFractionDigits: 0,
  maximumFractionDigits: account.showMoneyDecimals ? 2 : 0,
})
const moneyCompact = new Intl.NumberFormat(account.locale, {
  style: 'currency',
  currency: account.currency,
  notation: 'compact',
  maximumFractionDigits: 1,
})
const integer = new Intl.NumberFormat(account.locale, { maximumFractionDigits: 0 })
const tenths = new Intl.NumberFormat(account.locale, { maximumFractionDigits: 1 })

const quantity = new Intl.NumberFormat(account.locale, { maximumFractionDigits: 3 })

export const formatQuantity = (value: number) => quantity.format(value)
export const formatMoney = (value: number) => money.format(value)
export const formatMoneyCompact = (value: number) => moneyCompact.format(value)
export const formatNumber = (value: number) => integer.format(value)
/** En la unidad del vehículo. Un horómetro también lleva décimas. */
export const formatDistance = (value: number, unit: string) =>
  `${(unit === 'h' ? tenths : integer).format(value)} ${unit}`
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
