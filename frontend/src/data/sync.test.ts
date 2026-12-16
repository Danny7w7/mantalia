import { describe, expect, it, vi } from 'vitest'
import { createSync } from '@/data/sync'

const tick = () => new Promise((resolve) => setTimeout(resolve))

describe('cola de guardado', () => {
  it('junta lo que se hace de una vez y conserva el orden', async () => {
    const sent: string[][] = []
    const save = async (actions: string[]) => void sent.push(actions)
    const sync = createSync<string>({ save, onError: vi.fn(), onStale: vi.fn() })
    sync.push('conductor')
    sync.push('contrato')
    expect(sync.idle()).toBe(false)
    await tick()
    sync.push('pago')
    await tick()
    expect(sent).toEqual([['conductor', 'contrato'], ['pago']])
    expect(sync.idle()).toBe(true)
  })

  it('si algo falla, avisa y recarga cuando termina lo demás', async () => {
    const events: string[] = []
    let release = () => {}
    const sync = createSync<string>({
      save: async ([action]) => {
        if (action === 'malo') throw new Error('no')
        await new Promise<void>((resolve) => (release = resolve))
        events.push('guardado')
      },
      onError: () => events.push('error'),
      onStale: () => events.push('recarga'),
    })
    sync.push('malo')
    await Promise.resolve()
    sync.push('bueno')
    await tick()
    expect(events).toEqual(['error'])
    release()
    await tick()
    expect(events).toEqual(['error', 'guardado', 'recarga'])
  })

  it('recarga si el servidor calculó algo, sin darlo por fallo', async () => {
    const onStale = vi.fn()
    const sync = createSync<string>({ save: async () => true, onError: vi.fn(), onStale })
    sync.push('repostaje')
    await tick()
    expect(onStale.mock.calls).toEqual([[false]])
  })

  it('no sube los archivos de algo que no se guardó', async () => {
    const save = vi.fn().mockRejectedValueOnce(new Error('no')).mockResolvedValue(false)
    const sync = createSync<string>({ save, onError: vi.fn(), onStale: vi.fn() })
    const upload = vi.fn(async () => {})
    sync.push('gasto')
    sync.run(upload)
    await tick()
    expect(upload).not.toHaveBeenCalled()
    sync.push('gasto')
    sync.run(upload)
    await tick()
    expect(upload).toHaveBeenCalledOnce()
  })
})
