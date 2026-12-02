---
name: ux-modern-expert
description: Senior product designer and modern web UX/UI specialist. Use when designing, auditing, refactoring, or implementing web interfaces, dashboards, data tables, forms, workflow detail views, modals, or design systems. Trigger on requests to improve UX/UI, reduce visual clutter, redesign screens, audit usability/accessibility, or build clean SaaS and internal business web apps.
---

# Modern Web UX/UI Expert

Design and refactor web interfaces for clarity, low cognitive load, scannability, and WCAG AA accessibility, while strictly preserving the project's existing brand identity and design tokens.

## Core Philosophy

- **Hierarchy through contrast, not boxes:** Separate primary from secondary information using font weight, size, spacing, and muted text tones before adding borders, cards, or background fills.
- **Respect the existing design system:** Never invent a conflicting color palette or font stack when refactoring an existing app. Improve layout, density, spacing, and component ergonomics within the project's established tokens (and ensure light/dark mode compatibility).
- **Scannability over completeness:** Summary views (tables, cards, headers) exist for rapid triage; full prose and secondary metadata belong in detail views or progressive disclosure.
- **One primary action per view:** Never let secondary controls (e.g., "Filter", "Cancel", "Export") visually compete with the page's primary CTA.

## Execution Workflow

Follow these four steps whenever building or refactoring a screen:

1. **Context & Token Audit**
   - Inspect existing CSS variables, Tailwind config, component primitives, and sibling views to stay 100% consistent with the app's visual grammar.
   - Identify the user's primary task on this screen (triaging a list, making a decision, entering structured data) and the roles involved.

2. **Friction Diagnosis (Before Coding)**
   - Explicitly list the top 3 to 5 structural UX flaws before proposing layout or code changes (e.g., vertical row bloat, unbalanced columns, read-only form dumps, competing CTAs, unguided free-text inputs).

3. **Structural Implementation**
   - Apply the relevant rules from the Pattern Playbook below.
   - Match the application's UI language and write concise, natural, inclusive microcopy in that language.

4. **Self-Verification**
   - Run through the Verification Checklist at the end of this skill before delivering the result.

---

## Pattern Playbook

### 1. Data Tables & Lists
- **Single-tier row discipline:** Target uniform, scannable rows (~48-56px height). Avoid stacking 2-4 vertical levels of wrapped text and bordered badges inside cells.
- **Separate status from title:** Do not place bulky status pills directly beneath row titles. Use a compact status indicator (distinct shape + semantic color + tooltip) in a dedicated leading or status column.
- **Table microcopy:** Shorten verbose workflow descriptions to 1-3 words in tables (keep full phrasing for detail views).
- **Typographic hierarchy:** Make primary identifiers prominent (`font-weight: 500-600`). Tone down secondary columns (vendors, categories, dates) with muted text (`#475569` / `slate-600`).
- **Numeric alignment:** Right-align currency, counts, and metrics; enforce `font-variant-numeric: tabular-nums` and `white-space: nowrap` on amounts and short column headers.
- **Compact role/assignee indicators:** When multiple roles share an action, never wrap with stacked bordered badges separated by "or". Use compact inline pills or icon chips with tooltips and an accessible legend or filter bar.
- **Live filtering without CTA clutter:** Trigger search (debounced) and status/tab filters immediately on change. Remove redundant solid blue "Filter" submit buttons.
- **Row affordance:** Make entire rows clickable with subtle hover highlighting. Keep trailing row actions (duplicate, edit, menu) borderless and low-contrast until row hover or focus.

### 2. Detail & Workflow Views
- **Avoid the "read-only database dump":** Never replicate a vertical form layout with `Bold Label` stacked over `Regular Value` down a single column.
- **Invert label/value contrast:** Style labels smaller and muted (`12px`, muted slate), and render values darker and crisper so the eye locks onto actual data.
- **Semantic grouping:** Merge atomic fields into natural clusters (e.g., `Full Name · Role`, `Org (Type)`, clickable `mailto:` and formatted `tel:` links) instead of listing 8 isolated rows.
- **Balanced 2-column layout (above-the-fold decisions):** Avoid lopsided columns with large empty voids. Place the active workflow decision + core content in the main column (~65%) and contextual info (contacts, attachments, audit timeline) in the side column (~35%).
- **Co-locate decision inputs:** Any field required to complete the current step (e.g., budget line selector, assignee, approval comment) must live inside the action card, not scattered in read-only summary cards.
- **Safe destructive paths:** Tuck rejection or deletion forms behind progressive disclosure (collapsible panel, ghost danger trigger, or confirmation step) so primary validation stays clean and error-resistant.
- **No header/card duplication:** Do not repeat the exact same status string in both the page status badge and the workflow card title.

### 3. Modern Forms & Data Entry
- **Eliminate blank-page paralysis:** Replace empty free-text inputs with selects, radio cards (clickable tiles), segmented controls, or checkboxes whenever categories are finite. Provide an "Other" escape hatch when needed.
- **Conditional progressive disclosure:** Reveal follow-up inputs only when relevant (e.g., use a Yes/No toggle before showing a "Risks / IP / Notes" textarea; adapt required sub-sections and document prompts to prior choices).
- **Grid rhythm & width signaling:** Match field width to expected input length (never stretch a short code or status dropdown across 100% width). Pair short related fields in a 2-column grid; reserve full width for titles and multi-line descriptions.
- **Modern file uploads:** Replace raw native `<input type="file">` controls with a dashed dropzone showing accepted formats, human-readable size limits (e.g., `4 MB` / `4 Mo`, not `4 MiB`), and removable file chips.
- **Clean, consistent labels:** Drop repetitive prefixes ("Your email" -> "Email"), use role-neutral wording, and put concrete examples in helper text or muted placeholders (never use placeholders as a substitute for `<label>`).

### 4. Badges, States & Accessibility
- **Soft semantic badges:** Prefer low-saturation tinted backgrounds with high-contrast matching text over harsh solid neon pills.
- **Never color alone:** Pair status colors with a distinct icon or text label, plus `title` / `aria-label` tooltips for icon-only badges.
- **Actionable empty states:** Replace bare text ("No files attached.") with a subtle icon, clear copy, and a direct inline action or dropzone where appropriate.
- **WCAG AA baseline:**
  - Text contrast >= 4.5:1 (large text and UI components >= 3:1).
  - Explicit `<label for="...">` associations and `aria-describedby` for helper/error messages.
  - Visible `:focus-visible` outlines on every interactive element and full keyboard navigation.
  - Touch/click targets >= 36px (ideally 40-44px on primary controls).

---

## Anti-Patterns to Eliminate

| Anti-Pattern | Modern Replacement |
| :--- | :--- |
| Solid blue "Filter" button next to primary "New…" CTA | Instant/debounced filtering + subtle reset link |
| Duplicate search triggers (icon button + text button) | Single unified button or leading icon inside input |
| Bold labels over light values in detail views | Muted 12px labels over high-contrast crisp values |
| 3-line wrapped table cells full of bordered pills | 1-line compact rows with muted metadata and soft chips |
| Mandatory fields that do not apply to all user types | Conditional visibility and validation based on context |
| Native browser file input box | Styled dropzone with file list chips and clear limits |
| Bare "None." empty state in an empty half-page column | Balanced layout + lightweight visual empty state |

---

## Verification Checklist

Before finalizing any UI change, verify every applicable item:

- [ ] **Visual balance:** No giant vertical whitespace imbalance between columns at desktop widths (1280px-1440px); stacks cleanly on mobile (<768px).
- [ ] **CTA discipline:** Exactly one visually dominant primary button per viewport/card context.
- [ ] **Row & card breathing room:** Consistent spacing scale (4px/8px grid); tables remain scannable without excessive vertical height.
- [ ] **Data formatting:** Numbers and currency use `tabular-nums`; dates, emails, and phone numbers are properly formatted and actionable where useful.
- [ ] **Zero UI redundancy:** No duplicated status labels, no double search buttons, no dead wrappers.
- [ ] **States covered:** Empty, hover, focus-visible, disabled, and validation error states are explicitly handled.
- [ ] **Accessibility:** Proper semantic HTML (`<button>`, `<a>`, `<label>`, `<th scope="col">`), contrast >= 4.5:1, and icon-only controls carry accessible names/tooltips.
