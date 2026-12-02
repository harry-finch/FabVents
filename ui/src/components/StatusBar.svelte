<script lang="ts">
  // Barre d'état : moteur, perforations, taux d'ouverture et nervure mini
  // (R-045 : toujours sous les yeux, en orange avec une icône si la nervure
  // est sous le minimum ou si des perforations se touchent), temps de
  // calcul, position du curseur.
  import { TriangleAlert } from '@lucide/svelte';
  import { store } from '../lib/store.svelte';
  import { fmtLen, fmtLength, lengthUnit, num, pct } from '../lib/format';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { bridgeState, bridgeWarns } from '../lib/metrics';

  const f = $derived(store.frame);
  const m = $derived(f?.report.metrics ?? null);
  const minBridge = $derived(store.p.fabrication.min_bridge);
  const bridge = $derived(m ? bridgeState(m, minBridge) : 'none');
  const warn = $derived(bridgeWarns(bridge));
  const bridgeText = $derived(
    !m || bridge === 'none'
      ? ''
      : bridge === 'overlap'
        ? t('status.bridgeOverlap')
        : bridge === 'far'
          ? t('status.bridge', { v: `> ${fmtLen(m.bridge_search, store.units, 0)}` })
          : t('status.bridge', { v: fmtLen(m.bridge_min, store.units) }),
  );
  const metricsTip = $derived(bridge === 'thin' ? `${t('status.metricsHint')}\n${t('status.bridgeThin', { min: fmtLen(minBridge, store.units) })}` : t('status.metricsHint'));
</script>

<footer class="status">
  <span class="dot" class:off={store.engineState === 'failed'} class:wait={store.engineState === 'loading'}></span>
  <span>{t(`status.${store.engineState}`)}</span>
  {#if store.engineVersion}
    <span class="sep"></span>
    <span>{t('status.engine', { v: store.engineVersion })}</span>
  {/if}
  {#if f}
    <span class="sep"></span>
    <!-- Plaque sans perforation (R-038) : dit pourquoi il n'y en a aucune. -->
    <span class="tabular">{store.p.perforate === false ? t('status.holesOff') : t('status.holes', { n: num(f.report.metrics.holes, 0) })}</span>
    {#if m && store.p.perforate !== false}
      <span class="sep"></span>
      <!-- Lu par les lecteurs d'écran à la demande (pas de région annoncée :
           le taux change à chaque glissement). -->
      <span class="metrics tabular" data-status-metrics use:tip={metricsTip}>
        <span data-status-ratio>{pct(m.open_ratio, 1)}</span>
        {#if bridgeText}
          <span aria-hidden="true">·</span>
          <span class="bridge" class:warn data-status-bridge data-state={bridge}>
            {#if warn}<TriangleAlert size={12} />{/if}{bridgeText}{#if bridge === 'thin'}<span class="sr-only"> — {t('status.bridgeThin', { min: fmtLen(minBridge, store.units) })}</span>{/if}
          </span>
        {/if}
      </span>
    {/if}
    <span class="sep"></span>
    {#if store.computing}
      <span class="busy" role="status"><span class="pulse"></span>{t('status.computing')}</span>
    {:else}
      <span class="tabular">{t('status.compute', { ms: num(f.ms, 1) })}</span>
    {/if}
    {#if store.deferred}
      <span class="sep"></span>
      <span class="deferred">{t('status.deferred')}</span>
    {/if}
  {/if}
  <span class="grow"></span>
  {#if store.cursor}
    <span class="tabular">X {fmtLength(store.cursor.x, store.units, 1)} · Y {fmtLength(store.cursor.y, store.units, 1)} {lengthUnit(store.units)}</span>
  {/if}
</footer>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 24px;
    padding: 0 var(--s3);
    background: var(--bg-chrome);
    border-top: 1px solid var(--border);
    color: var(--text-muted);
    font-size: var(--fs-xs);
    white-space: nowrap;
    overflow: hidden;
  }

  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--success);
  }

  .dot.wait {
    background: var(--warning);
  }

  .dot.off {
    background: var(--danger);
  }

  .sep {
    width: 1px;
    height: 12px;
    background: var(--border-strong);
  }

  .grow {
    flex: 1;
  }

  .deferred {
    color: var(--warning);
  }

  .metrics {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--text-secondary);
  }

  .bridge {
    display: inline-flex;
    align-items: center;
    gap: 3px;
  }

  .bridge.warn {
    color: var(--warning);
  }

  .busy {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
  }

  .pulse {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--accent);
    animation: pulse 1s ease-in-out infinite;
  }

  @keyframes pulse {
    50% {
      opacity: 0.25;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .pulse {
      animation: none;
    }
  }
</style>
