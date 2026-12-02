// Contenu de l'aide (R-049) : étapes de la prise en main et tableau des
// raccourcis, par groupe. Module pur (clés de traduction seulement) : testé
// par `help.test.ts`, qui vérifie que chaque clé existe en français et en
// anglais et que l'aide couvre les fonctions des versions 1.1 à 1.5.

/** Documentation complète : le README du dépôt, tant que la documentation
 *  utilisateur (R-013) n'est pas publiée. */
export const DOCS_URL = 'https://github.com/harry-finch/FabVents#readme';

/** Étapes de la prise en main, dans l'ordre du travail (`help.steps.<id>`). */
export const HELP_STEPS = ['gallery', 'plate', 'controllers', 'tabs', 'engrave', 'check', 'export', 'situation'] as const;

/** Groupes de raccourcis : [touche, clé du libellé]. Une touche qui commence
 *  par `help.` est elle-même une clé de traduction (« Molette »). */
export const SHORTCUT_GROUPS = [
  {
    id: 'canvas',
    keys: [
      ['V', 'help.keys.select'],
      ['H', 'help.keys.hand'],
      ['P', 'help.keys.point'],
      ['L', 'help.keys.line'],
      ['C', 'help.keys.curve'],
      ['I', 'help.keys.image'],
      ['N', 'help.keys.noise'],
      ['R', 'help.keys.ruler'],
      ['1 – 7', 'help.keys.channel'],
      ['F', 'help.keys.fit'],
      ['⌫', 'help.keys.delete'],
      ['← ↑ → ↓', 'help.keys.nudge'],
      ['help.nodes', 'help.keys.nodes'],
      ['help.context', 'help.keys.context'],
      ['help.wheel', 'help.keys.zoom'],
      ['help.space', 'help.keys.pan'],
      ['help.escape', 'help.keys.escape'],
    ],
  },
  {
    id: 'app',
    keys: [
      ['⌘Z / ⇧⌘Z', 'help.keys.undo'],
      ['⌘O / ⌘S', 'help.keys.file'],
      ['⌘E', 'help.keys.export'],
      ['?', 'help.keys.help'],
    ],
  },
  {
    id: 'keyboard',
    keys: [
      ['F6 / ⇧F6', 'help.keys.zones'],
      ['Tab / ⇧Tab', 'help.keys.canvasTab'],
      ['help.groups', 'help.keys.groups'],
      ['help.scrub', 'help.keys.scrub'],
    ],
  },
] as const;
