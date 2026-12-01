<script lang="ts">
  // Panneau droit du mode « En situation » (R-032) : la photo (changer,
  // replacer la plaque, retirer), la matière (aspects nommés ou couleur
  // unie), le fond vu à travers les perforations (photo, couleur,
  // rétroéclairage) et l'export de l'image à la résolution de la photo.
  // Photo et placement restent sur le poste, hors du fichier de projet : le
  // panneau le dit.
  import { ImageDown, ImagePlus, RotateCcw, Trash2, FileImage } from '@lucide/svelte';
  import Section from './Section.svelte';
  import Field from './Field.svelte';
  import NumField from './NumField.svelte';
  import Segmented from './Segmented.svelte';
  import { situation, type FinishChoice } from '../lib/situation.svelte';
  import { FINISHES, finishSwatch } from '../lib/materials';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import type { Background } from '../lib/situation-render';

  const photo = $derived(situation.photo);
  const look = $derived(situation.look);
  const choices = $derived<{ id: FinishChoice; swatch: string }[]>([
    ...FINISHES.map((f) => ({ id: f.id as FinishChoice, swatch: finishSwatch(f.id) })),
    { id: 'color', swatch: look.color },
  ]);
  const canExport = $derived(!!photo && situation.placed && !!store.frame && !situation.busy);

  function finishKey(e: KeyboardEvent, i: number) {
    const d = { ArrowRight: 1, ArrowDown: 2, ArrowLeft: -1, ArrowUp: -2 }[e.key];
    if (!d) return;
    e.preventDefault();
    const n = choices.length;
    const j = (i + d + n) % n;
    situation.setLook({ finish: choices[j].id });
    const group = (e.currentTarget as HTMLElement).parentElement;
    (group?.children[j] as HTMLElement | undefined)?.focus();
  }
</script>

{#snippet colorInput(value: string, label: string, onchange: (v: string) => void)}
  <label class="color">
    <input type="color" {value} aria-label={label} oninput={(e) => onchange((e.currentTarget as HTMLInputElement).value)} />
    <span class="hex tabular">{value.toUpperCase()}</span>
  </label>
{/snippet}

<aside class="panel" aria-label={t('situation.panel')}>
  <Section id="situation.photo" title={t('situation.photo')}>
    {#if photo}
      <div class="file">
        <FileImage size={14} />
        <span class="fname" use:tip={photo.name}>{photo.name}</span>
        <span class="dims tabular">{photo.width} × {photo.height} px</span>
      </div>
      <div class="actions">
        <button class="btn" type="button" disabled={situation.busy} use:tip={t('situation.changeHint')} onclick={() => situation.pick()}><ImagePlus size={14} />{t('situation.change')}</button>
        <button class="btn" type="button" use:tip={t('situation.resetHint')} onclick={() => situation.resetPlacement()}><RotateCcw size={14} />{t('situation.reset')}</button>
        <button class="btn quiet icon" type="button" aria-label={t('situation.remove')} use:tip={t('situation.remove')} onclick={() => situation.clear()}><Trash2 size={14} /></button>
      </div>
    {:else}
      <button class="btn wide" type="button" disabled={situation.busy} onclick={() => situation.pick()}><ImagePlus size={14} />{t('situation.choose')}</button>
    {/if}
    <p class="note">{t('situation.kept')}</p>
  </Section>

  <Section id="situation.material" title={t('situation.material')}>
    <div class="swatches" role="radiogroup" aria-label={t('situation.material')}>
      {#each choices as c, i (c.id)}
        <button
          type="button"
          role="radio"
          class="swatch"
          class:on={look.finish === c.id}
          aria-checked={look.finish === c.id}
          tabindex={look.finish === c.id ? 0 : -1}
          onclick={() => situation.setLook({ finish: c.id })}
          onkeydown={(e) => finishKey(e, i)}
          use:tip={t(`situation.finishes.${c.id}`)}
        >
          <span class="chip" style:background={c.swatch}></span>
          <span class="sname">{t(`situation.finishes.${c.id}`)}</span>
        </button>
      {/each}
    </div>
    {#if look.finish === 'color'}
      <Field label={t('situation.color')} hint={t('situation.colorHint')}>
        {@render colorInput(look.color, t('situation.color'), (v) => situation.setLook({ color: v }))}
      </Field>
    {/if}
  </Section>

  <Section id="situation.background" title={t('situation.background')}>
    <p class="sub">{t('situation.through')}</p>
    <Segmented
      label={t('situation.background')}
      value={look.background}
      onchange={(v: Background) => situation.setLook({ background: v })}
      options={[
        { id: 'photo', label: t('situation.backgrounds.photo'), hint: t('situation.backgroundHints.photo') },
        { id: 'color', label: t('situation.backgrounds.color'), hint: t('situation.backgroundHints.color') },
        { id: 'light', label: t('situation.backgrounds.light'), hint: t('situation.backgroundHints.light') },
      ]}
    />
    {#if look.background === 'color'}
      <Field label={t('situation.color')}>
        {@render colorInput(look.backColor, t('situation.color'), (v) => situation.setLook({ backColor: v }))}
      </Field>
    {:else if look.background === 'light'}
      <Field label={t('situation.light')} hint={t('situation.lightHint')}>
        {@render colorInput(look.lightColor, t('situation.light'), (v) => situation.setLook({ lightColor: v }))}
      </Field>
      <NumField label={t('situation.intensity')} hint={t('situation.intensityHint')} kind="percent" decimals={0} step={5} min={0} max={1} value={look.intensity} onchange={(v) => situation.setLook({ intensity: v })} />
    {/if}
  </Section>

  <Section id="situation.image" title={t('situation.image')}>
    <button class="btn wide" type="button" disabled={!canExport} onclick={() => void situation.exportPng()}><ImageDown size={14} />{t('situation.export')}</button>
    <p class="note">
      {#if photo}{t('situation.exportHint', { w: photo.width, h: photo.height })}{:else}{t('situation.exportNoPhoto')}{/if}
    </p>
  </Section>
</aside>

<style>
  .panel {
    background: var(--bg-panel);
    border-left: 1px solid var(--border);
    overflow-y: auto;
    min-height: 0;
  }

  .file {
    display: grid;
    grid-template-columns: 14px minmax(0, 1fr) auto;
    align-items: center;
    gap: 6px;
    min-height: var(--control-h);
    color: var(--text-secondary);
  }

  .fname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-primary);
    font-weight: 500;
  }

  .dims {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .actions {
    display: flex;
    gap: var(--s1);
  }

  .actions .btn:not(.icon) {
    flex: 1;
    min-width: 0;
    overflow: hidden;
  }

  .wide {
    width: 100%;
    justify-content: center;
  }

  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    line-height: 1.45;
  }

  .sub {
    margin: var(--s1) 0 0;
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-section);
  }

  /* Aspects : grille de deux colonnes, pastille et nom, segment en relief. */
  .swatches {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2px;
    padding: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .swatch {
    display: flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    height: calc(var(--control-h) - 4px);
    padding: 0 4px;
    border: 0;
    border-radius: 3px;
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    font-weight: 500;
    text-align: left;
  }

  .swatch:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .swatch.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }

  .chip {
    flex: none;
    width: 12px;
    height: 12px;
    border-radius: 3px;
    box-shadow: inset 0 0 0 1px var(--swatch-edge);
  }

  .sname {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* Couleur : pastille native et valeur hexadécimale. */
  .color {
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: var(--control-h);
    padding: 0 var(--s2) 0 3px;
    background: var(--bg-control);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    cursor: pointer;
  }

  .color:hover {
    border-color: var(--border-strong);
  }

  .color:focus-within {
    border-color: var(--accent);
  }

  .color input {
    width: 22px;
    height: 20px;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
  }

  .color input::-webkit-color-swatch-wrapper {
    padding: 0;
  }

  .color input::-webkit-color-swatch {
    border: 0;
    border-radius: 3px;
    box-shadow: inset 0 0 0 1px var(--swatch-edge);
  }

  .color input::-moz-color-swatch {
    border: 0;
    border-radius: 3px;
  }

  .hex {
    color: var(--text-primary);
    font-size: var(--fs-sm);
  }
</style>
