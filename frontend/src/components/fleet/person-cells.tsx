import type { ReactNode } from 'react'
import { DocumentPill } from '@/components/fleet/document-pill'
import { StatusPill } from '@/components/fleet/status-pill'
import { daysBetween, formatDate } from '@/lib/dates'
import { initials } from '@/lib/format'
import { toneForDays } from '@/lib/upkeep'
import type { ISODate } from '@/types/fleet'

interface IdentityProps {
  name: string
  detail: string
  /** Lo que va junto al nombre. */
  children?: ReactNode
}

export function Identity({ name, detail, children }: IdentityProps) {
  return (
    <div className="flex min-w-0 items-center gap-3">
      <span
        className="flex size-9 shrink-0 items-center justify-center rounded-full border border-line bg-elevated text-xs font-semibold text-ink-secondary"
        aria-hidden="true"
      >
        {initials(name)}
      </span>
      <div className="min-w-0">
        <div className="flex items-center gap-1.5 font-medium text-ink">
          <span className="truncate">{name}</span>
          {children}
        </div>
        <p className="truncate text-xs text-ink-secondary">{detail}</p>
      </div>
    </div>
  )
}

interface LicenseProps {
  person: { licenseCategory: string; licenseExpiresOn: ISODate | null }
  today: ISODate
}

export function License({ person, today }: LicenseProps) {
  if (!person.licenseExpiresOn) return <StatusPill tone="idle">Sin registrar</StatusPill>
  const daysLeft = daysBetween(today, person.licenseExpiresOn)
  return (
    <div>
      <DocumentPill tone={toneForDays(daysLeft)} daysLeft={daysLeft} />
      <p className="mt-1 whitespace-nowrap pl-2 text-xs text-ink-secondary">
        {[person.licenseCategory, formatDate(person.licenseExpiresOn)].filter(Boolean).join(' · ')}
      </p>
    </div>
  )
}
