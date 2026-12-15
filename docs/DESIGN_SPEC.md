# UltraSpeedReader — Design Specification (`redesign`)

A deliberately engineered, **TIDAL-inspired monochrome precision interface** designed for high-speed scientific reading on desktop and mobile. Built to eliminate generic SaaS/"vibecoded" visual tropes.

---

## 1. Anti-Patterns (Strictly Banned)
- **Zero drop shadows** (`box-shadow: none`) — separate elevation strictly through surface luminance and crisp `1px` hairline borders.
- **Zero decorative gradients** or glowing blurs.
- **Zero pill-shaped buttons** (`999px`) or bubbly `16px+` rounded cards — use sharp, deliberate `4px–6px` radii on buttons/inputs and `8px` on primary containers.
- **Zero smooth area-fill charts** — replace the generic bezier area-fill graph with a crisp **solid monochrome continuous line graph** + dotted target/max datum line with inline max label.

---

## 2. Color Tokens (90% Neutral / 9% Ink / ≤1% Focal Accent)

### AMOLED Dark Mode (Default)
| Role | Token | Hex | Usage |
| :--- | :--- | :--- | :--- |
| Canvas | `--bg-canvas` | `#050506` | Deep breathable AMOLED base |
| Surface 1 | `--bg-surface` | `#0E0E10` | Panels, modals, bottom dock |
| Surface 2 | `--bg-surface-elevated` | `#161619` | Inputs, keycaps, hover states |
| Surface 3 | `--bg-surface-hover` | `#202024` | Active hover surface |
| Hairline Border | `--border-subtle` | `#222227` | `1px` structural dividers |
| Strong Hairline | `--border-strong` | `#34343B` | Interactive control outlines |
| Primary Ink | `--text-primary` | `#F7F7F8` | High-contrast headings & words |
| Secondary Ink | `--text-muted` | `#8E8E98` | Labels, breadcrumbs, metadata |
| Inverted Surface | `--invert-bg` | `#F7F7F8` | Primary CTA & selected/pressed fill |
| Inverted Ink | `--invert-fg` | `#050506` | Text/icons on inverted fill |
| ORP Focal Accent | `--accent-focal` | `#E56B55` | Focal pivot character & crosshair ONLY |

### Snow Light Mode
| Role | Token | Hex | Usage |
| :--- | :--- | :--- | :--- |
| Canvas | `--bg-canvas` | `#FAFAFC` | Crisp modern snow base |
| Surface 1 | `--bg-surface` | `#FFFFFF` | Pure snow panels & dock |
| Surface 2 | `--bg-surface-elevated` | `#F2F2F5` | Inputs, keycaps, recessed viewport |
| Surface 3 | `--bg-surface-hover` | `#E7E7EC` | Active hover surface |
| Hairline Border | `--border-subtle` | `#E2E2E8` | `1px` structural dividers |
| Strong Hairline | `--border-strong` | `#C8C8D2` | Interactive control outlines |
| Primary Ink | `--text-primary` | `#0B0B0D` | Crisp ink headings & words |
| Secondary Ink | `--text-muted` | `#62626E` | Labels, breadcrumbs, metadata |
| Inverted Surface | `--invert-bg` | `#0B0B0D` | Primary CTA & selected/pressed fill |
| Inverted Ink | `--invert-fg` | `#FFFFFF` | Text/icons on inverted fill |
| ORP Focal Accent | `--accent-focal` | `#D9422B` | Focal pivot character & crosshair ONLY |

---

## 3. Signature Interaction: Color-Inversion & Tactile Motion
- **Noticeable Color Inversion (`200ms cubic-bezier(0.22, 1, 0.36, 1)`):**
  - Default interactive buttons, chips, and **tags** (strictly `border-radius: 4px` — never `999px`): dark bg + crisp white ink (Dark Mode) / snow bg + crisp black ink (Light Mode).
  - When **selected, checked, active, pressed, or long-tapped**: smoothly invert to white bg + black ink (Dark Mode) / black bg + white ink (Light Mode).
- **Tactile Press Feedback:** `transform: scale(0.965)` on `:active` / `.is-pressed` with a snappy `140ms` spring release so every tap feels physical.
- **Screen, Modal & Focus Transitions:**
  - Screen switch: `240ms` opacity + subtle `8px` vertical glide.
  - Modals: `220ms` backdrop fade + `260ms` card settle.
  - Pause / Resume: `650–700ms` calm focus/settle animation on `.reader-stage`.
  - Floating Reorder: live 1:1 pointer tracking + `190ms` FLIP sibling swap.
- **Reduced Motion Fallback:** Under `@media (prefers-reduced-motion: reduce)`, collapse all transform glides, springs, and keyframe pulses to instant transitions or simple opacity fades (`<= 120ms`).

---

## 4. Typography & Spacing Scale
- **Spacing Scale:** Strict `4px` / `8px` increments (`4, 8, 12, 16, 24, 32`).
- **UI Sans:** System neo-grotesque (`Inter`, `SF Pro Display`, `Segoe UI`, `Roboto`, `system-ui`).
- **Telemetry & RSVP Mono:** `JetBrains Mono`, `Fira Code`, `ui-monospace` with `font-variant-numeric: tabular-nums` on all dynamic counters, WPM readouts, and percentages.
