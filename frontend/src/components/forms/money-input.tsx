import type { ComponentProps } from 'react'
import { DecimalInput } from '@/components/forms/decimal-input'
import { NumberInput } from '@/components/forms/number-input'
import { account } from '@/lib/account'

type MoneyInputProps = Omit<ComponentProps<typeof NumberInput>, 'unit'>

/** Con decimales solo si la cuenta los usa. */
export const MoneyInput = (props: MoneyInputProps) =>
  account.showMoneyDecimals ? (
    <DecimalInput {...props} price />
  ) : (
    <NumberInput {...props} unit="money" />
  )
