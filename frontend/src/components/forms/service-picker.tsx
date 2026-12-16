import { ChoicePicker } from '@/components/forms/choice-picker'
import { serviceKey, serviceLabel } from '@/lib/catalog'
import { namedService, serviceChoices } from '@/lib/services'
import { useFleet } from '@/store/fleet-store'

interface ServicePickerProps {
  id?: string
  /** Clave del servicio, como la da `serviceKey`. */
  value: string
  onChange: (key: string) => void
  'aria-label'?: string
  'aria-invalid'?: boolean
  'aria-describedby'?: string
}

/** Elegir un servicio por su nombre o agregar uno que no está en la lista. */
export function ServicePicker(props: ServicePickerProps) {
  const { data, dispatch } = useFleet()
  const choices = serviceChoices(data.services)
  return (
    <ChoicePicker
      {...props}
      noun="servicio"
      choices={[...choices].map(([key, ref]) => ({ key, label: serviceLabel(ref) }))}
      onAdd={(name) => {
        // Si ya existe con ese nombre, se elige en vez de repetirlo.
        const service = namedService(name, choices)
        const key = serviceKey(service)
        if (!choices.has(key)) dispatch({ type: 'service/added', service })
        return key
      }}
    />
  )
}
