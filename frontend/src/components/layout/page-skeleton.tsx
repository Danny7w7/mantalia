import { Skeleton } from '@/components/ui/skeleton'

/** Misma distribución que el Resumen, para que nada salte al cargar. */
export function PageSkeleton() {
  return (
    <div className="space-y-5" role="status" aria-label="Cargando">
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        {Array.from({ length: 4 }, (_, i) => (
          <div key={i} className="space-y-4 rounded-xl border border-line bg-surface p-5">
            <Skeleton className="h-5 w-32" />
            <Skeleton className="h-8 w-40" />
            <Skeleton className="h-3 w-full" />
          </div>
        ))}
      </div>
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        <div className="space-y-4 rounded-xl border border-line bg-surface p-5 lg:col-span-8">
          <Skeleton className="h-8 w-72 max-w-full" />
          {Array.from({ length: 7 }, (_, i) => (
            <Skeleton key={i} className="h-12" />
          ))}
        </div>
        <div className="space-y-4 rounded-xl border border-line bg-surface p-5 lg:col-span-4">
          <Skeleton className="h-5 w-36" />
          {Array.from({ length: 6 }, (_, i) => (
            <Skeleton key={i} className="h-10" />
          ))}
        </div>
      </div>
    </div>
  )
}
