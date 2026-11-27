/**
 * Annonce une vue de la page d'une activité, une fois par activité ouverte, et
 * côté navigateur seulement : le rendu serveur et ses relectures ne comptent
 * pas. Un échec ne coûte rien à la page.
 */
export function useActivityView(sessionId: () => string | null | undefined): void {
  if (import.meta.server) return
  const api = useApi()
  const route = useRoute()
  let announced: string | null = null
  const param = (value: unknown): string | null => (typeof value === 'string' && value ? value : null)

  onMounted(() => {
    watch(
      sessionId,
      (id) => {
        if (!id || id === announced) return
        announced = id
        api.audience
          .recordView(id, {
            path: route.path,
            referrer: document.referrer || null,
            utm_source: param(route.query.utm_source),
            utm_medium: param(route.query.utm_medium),
            utm_campaign: param(route.query.utm_campaign),
          })
          .catch(() => {})
      },
      { immediate: true },
    )
  })
}
