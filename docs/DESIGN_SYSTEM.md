# Design System

Reference for the design tokens used by the components in `ui/`. The CSS files are the source of truth; update this page when they change.

| File | Contents |
|---|---|
| [`ui/components/themes.css`](../ui/components/themes.css) | `--ak-*` colour and shadow tokens for every theme |
| [`ui/components/rtl.css`](../ui/components/rtl.css) | `--ak-space-*` spacing scale |
| [`ui/components/precision-fintech-tokens.css`](../ui/components/precision-fintech-tokens.css) | `--pf-*` tokens for the `PrecisionFintech` component |
| [`ui/tailwind.config.js`](../ui/tailwind.config.js) | Tailwind names mapped to those variables |

Design source: [Anchor Kit Branding Kit (Figma)](https://www.figma.com/design/dXlpwxRaTaoUcVHVbV79cM/Anchor-Kit-Branding-Kit?node-id=0-1).

## Themes

| Theme | Manual | Automatic |
|---|---|---|
| Light (default) | `data-theme="light"` | No preference |
| Dark | `data-theme="dark"` | `prefers-color-scheme: dark` |
| High contrast | `data-theme="high-contrast"` | `prefers-contrast: more` |

High contrast takes precedence over a light or dark `data-theme` set by a nested component. `prefers-reduced-motion: reduce` disables animations and transitions in every theme.

## Colours

### Core

| Token | Light | Dark | High contrast |
|---|---|---|---|
| `--ak-bg` | `#eef2fa` | `#050810` | `#000000` |
| `--ak-surface` | `#ffffff` | `#080c18` | `#000000` |
| `--ak-surface-2` | `#f3f4f6` | `#0f1629` | `#000000` |
| `--ak-surface-3` | `#fafafa` | `#111827` | `#000000` |
| `--ak-border` | `#e5e7eb` | `#1e2d45` | `#ffffff` |
| `--ak-border-2` | `#ccd4e8` | `#18243d` | `#ffffff` |
| `--ak-text` | `#1e2a45` | `#dde6f5` | `#ffffff` |
| `--ak-text-muted` | `#6b7280` | `#6b7280` | `#ffffff` |
| `--ak-text-subtle` | `#9ca3af` | `#4b5563` | `#ffffff` |
| `--ak-accent` | `#3b82f6` | `#3b82f6` | `#ffff00` |
| `--ak-accent-hover` | `#2563eb` | `#60a5fa` | `#ffff00` |

### Semantic groups

Each group is defined for all themes in `themes.css`.

| Group | Tokens |
|---|---|
| Transaction status | `--ak-status-{initiated,pending,processing,completed,failed,awaiting-user,refunded}-{color,bg,border}` |
| KYC level | `--ak-kyc-{none,basic,full,enhanced}-{color,bg,border}` |
| Health tier | `--ak-health-{healthy,fair,poor}-{color,bg,border}` |
| HTTP method | `--ak-method-{get,post,put,delete,patch}-{color,bg}` |
| Error | `--ak-error-{bg,border,text}` |
| Code | `--ak-code-{bg,text,curl}` |
| Skeleton | `--ak-skeleton-{base,shimmer}` |
| Shadow | `--ak-shadow-{sm,md}` |

## Typography

There are no `--ak-*` font tokens; components using the `--ak-*` palette set their own font families. `PrecisionFintech` defines these, and Tailwind exposes some of them:

| Token | Value | Tailwind |
|---|---|---|
| `--pf-font-mono` | `'DM Mono', 'Courier New', monospace` | `font-mono` |
| `--pf-font-display` | `'Syne', sans-serif` | `font-display` |
| `--pf-font-size-base` | `11px` | `text-base` |

The full `--pf-font-size-*` scale is `xs` 9px, `sm` 10px, `base` 11px, `md` 13px, `lg` 15px, `xl` 18px, `2xl` 26px, `hero` 48px.

## Spacing: the 8pt grid

Prefer multiples of 8px. The 4px, 12px and 20px half-steps are for tight spacing inside components.

| Token | Value | | Token | Value |
|---|---|---|---|---|
| `--ak-space-0` | 0 | | `--ak-space-6` | 24px |
| `--ak-space-1` | 4px | | `--ak-space-8` | 32px |
| `--ak-space-2` | 8px | | `--ak-space-10` | 40px |
| `--ak-space-3` | 12px | | `--ak-space-12` | 48px |
| `--ak-space-4` | 16px | | `--ak-space-16` | 64px |
| `--ak-space-5` | 20px | | `--ak-space-20` | 80px |

Tailwind's `sm`, `lg`, `xl` and `2xl` spacing keys map to `--pf-spacing-*`: 8px, 16px, 20px and 24px.

## Icons

Icons are inline SVG React components, with no icon library dependency. Shared playground icons live in [`PlaygroundIcons.tsx`](../ui/components/playground/PlaygroundIcons.tsx). For new icons, follow its conventions: a `0 0 24 24` view box, `stroke="currentColor"` so the icon inherits the theme's text colour, and a stroke width of 2.

## Tailwind colours

`ak-bg`, `ak-surface`, `ak-border`, `ak-text` and `ak-text-muted` map to the matching `--ak-*` variables, so `bg-ak-surface` follows the active theme. The `pf-*` colours map to `--pf-*` variables, which are only defined when `precision-fintech-tokens.css` is loaded.
