import type { ComponentProps } from 'react'
import { DecimalInput } from '@/components/forms/decimal-input'
import { NumberInput } from '@/components/forms/number-input'

type OdometerInputProps = Omit<ComponentProps<typeof NumberInput>, 'unit' | 'suffix'> & {
  /** Unidad del vehículo; sin vehículo, la de la cuenta. */
  distanceUnit: string | undefined
}

/** Odómetro en la unidad del vehículo. Un horómetro también lleva décimas. */
export function OdometerInput({ distanceUnit, ...props }: OdometerInputProps) {
  return distanceUnit === 'h' ? (
    <DecimalInput {...props} price suffix="h" />
  ) : (
    <NumberInput {...props} unit="distance" suffix={distanceUnit} />
  )
}
