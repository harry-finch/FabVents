<script lang="ts">
  // Pictogramme d'une forme de perforation (trait, couleur du texte), même
  // graisse que les icônes Lucide.
  import type { ShapeType } from '../lib/types';

  let { type, size = 16 }: { type: ShapeType; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true">
  {#if type === 'circle'}
    <circle cx="12" cy="12" r="8" />
  {:else if type === 'rectangle'}
    <rect x="4" y="7" width="16" height="10" rx="2.5" />
  {:else if type === 'polygon'}
    <polygon points="7.5,19.8 16.5,19.8 21,12 16.5,4.2 7.5,4.2 3,12" />
  {:else if type === 'star'}
    <polygon points="12,3 14.4,9.3 21,9.6 15.8,13.8 17.6,20.3 12,16.6 6.4,20.3 8.2,13.8 3,9.6 9.6,9.3" />
  {:else if type === 'bridged_ring'}
    <path d="M19.42 15A8 8 0 0 1 15 19.42M9 19.42A8 8 0 0 1 4.58 15M4.58 9A8 8 0 0 1 9 4.58M15 4.58A8 8 0 0 1 19.42 9" stroke-width="3" stroke-linecap="round" />
  {:else if type === 'diamond'}
    <polygon points="12,3 20,12 12,21 4,12" />
  {:else if type === 'cross'}
    <polygon points="9.5,3 14.5,3 14.5,9.5 21,9.5 21,14.5 14.5,14.5 14.5,21 9.5,21 9.5,14.5 3,14.5 3,9.5 9.5,9.5" />
  {:else if type === 'chevron'}
    <polygon points="16.5,12 7.5,21 7.5,16.5 12,12 7.5,7.5 7.5,3" />
  {:else if type === 'ellipse'}
    <ellipse cx="12" cy="12" rx="9" ry="5.5" />
  {:else if type === 'leaf'}
    <path d="M3 12A10.6 10.6 0 0 1 21 12A10.6 10.6 0 0 1 3 12Z" />
  {:else if type === 'custom'}
    <path d="M4 20l1.5-5.5L16 4l4 4L9.5 18.5zM13.5 6.5l4 4" />
  {:else}
    <rect x="3" y="8.5" width="18" height="7" rx="3.5" />
  {/if}
</svg>
