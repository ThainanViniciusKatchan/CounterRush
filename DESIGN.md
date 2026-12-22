# TACTICAL HUB --- Design Specification

> **Purpose:** guide a UI/UX or coding LLM to design and implement an
> original desktop companion for Counter-Strike 2.\
> **Status:** visual and interaction specification; not a claim that
> backend integrations already exist.\
> **Working name:** TACTICAL HUB (replaceable).

## 1. Product direction

Create a desktop application that brings together game performance
analysis, reversible optimization workflows, competitive loadouts,
crosshair customization, clip management, and esports information.

The product may serve a similar *user need* to other CS2 companion
products, but must have its own visual identity, information
architecture, interaction patterns, component shapes, spacing, and
screen compositions.

### Core principles

-   **Actionable first:** the user should understand the PC/game status
    and the next useful action immediately.
-   **Transparent optimization:** explain what each optimization
    changes, show its risk/reversibility, and provide rollback.
-   **Player-owned presets:** users can create, duplicate, rename,
    import, export, and compare their own profiles.
-   **Fast navigation:** common tasks should be reachable in one or two
    interactions.
-   **Trustworthy data:** distinguish live measurements, saved values,
    estimates, and illustrative demo data.
-   **Keyboard friendly:** provide shortcuts for navigation and frequent
    actions.

## 2. Originality and non-plagiarism constraints

Use the reference product only to understand the broad category and
feature needs. Do **not** reproduce its exact layout, screenshots,
illustrations, copy, icon combinations, colors, component geometry,
navigation order, or distinctive visual details.

The implementation must: - Use the TACTICAL HUB visual system described
below, not a pixel recreation. - Create original icons or use a
consistent licensed icon library. - Use newly composed charts, cards,
editor layouts, and empty states. - Write original labels, descriptions,
onboarding copy, and help text. - Avoid copying brand names, logos,
artwork, player portraits, team marks, or proprietary assets. - Use
generic CS2-inspired imagery only where permitted; otherwise use
original abstract maps, grids, and geometric illustrations. - Treat all
example metrics in mockups as **sample data**, never as claims about
actual performance.

## 3. Target platform and window

-   Primary target: Windows desktop, minimum supported content size 1100
    × 700 px.
-   Recommended working size: 1440 × 900 px.
-   Resizable window with native minimize, maximize, and close controls.
-   Keep critical actions visible without requiring vertical scrolling
    at the recommended size.
-   At narrower widths, collapse the sidebar to an icon rail and stack
    multi-column cards.
-   Respect Windows display scaling and keyboard navigation.

## 4. Visual identity

### 4.1 Art direction

**Theme:** technical esports workstation --- precise, calm,
high-contrast, performance-oriented.

Avoid a generic "RGB gamer" look. Use a restrained dark interface with
one vivid accent, subtle grid motifs, and clear data visualization.

### 4.2 Color tokens

  -----------------------------------------------------------------------
  Token                   Suggested value         Use
  ----------------------- ----------------------- -----------------------
  `bg.canvas`             `#080D14`               Application background

  `bg.sidebar`            `#0B121C`               Navigation rail

  `bg.surface`            `#111B28`               Main cards

  `bg.elevated`           `#172333`               Menus, dialogs,
                                                  selected surfaces

  `border.subtle`         `#263548`               Card and divider
                                                  borders

  `text.primary`          `#F2F6FA`               Main text

  `text.secondary`        `#A6B4C5`               Supporting text

  `text.muted`            `#718197`               Metadata and disabled
                                                  text

  `accent.primary`        `#B7F52A`               Main action, selected
                                                  state, positive metric

  `accent.hover`          `#C9FF4C`               Hover state

  `status.success`        `#55D69E`               Healthy/complete

  `status.warning`        `#F4B84A`               Caution

  `status.danger`         `#F16B72`               Error/destructive

  `chart.secondary`       `#8395AA`               Baseline and comparison
                                                  series
  -----------------------------------------------------------------------

Do not use the accent on every control. Reserve it for primary actions,
selected navigation, key values, and meaningful status.

### 4.3 Typography

-   Suggested family: **Inter**, **Manrope**, or another readable UI
    sans-serif.
-   Page title: 24--28 px, semibold.
-   Section title: 15--18 px, semibold.
-   Body: 13--14 px.
-   Metadata: 11--12 px.
-   Numeric performance values: tabular numerals, 28--36 px.
-   Avoid condensed display fonts for long labels.

### 4.4 Shape, spacing, and depth

-   8 px base spacing scale.
-   Main card radius: 12 px.
-   Small controls radius: 7--9 px.
-   Buttons height: 36--42 px.
-   Cards use thin borders; avoid heavy shadows.
-   Use subtle separators rather than nested boxes everywhere.
-   Grid/technical decoration should remain low contrast and never
    compete with data.

## 5. Application shell and navigation

Use a **top system bar + left navigation rail + content workspace**. The
content workspace should be the visual focus.

### Top system bar

-   Product mark and name on the left.
-   Game integration state: `CS2 detectado`, `Não detectado`, or
    `Conectando`.
-   PC selector / detected device summary.
-   Notification center.
-   User menu.
-   Window controls.

### Left navigation

1.  **Visão geral** --- system state and quick actions.
2.  **Desempenho** --- benchmark history and optimization profiles.
3.  **Loadouts** --- grouped game configuration presets.
4.  **Mira** --- focused crosshair editor.
5.  **Clips** --- recordings, replay buffer, and editor.
6.  **Esports** --- matches, news, rankings, and teams.
7.  **Configurações** --- app, integrations, capture, privacy, and
    support.

Navigation must use a clear selected state and descriptive tooltips when
collapsed. Do not reproduce the reference product's exact labels/order
if the product strategy calls for a different taxonomy.

## 6. Screen specifications

### 6.1 Visão geral

**Goal:** summarize PC readiness, current game connection, and
performance at a glance.

Recommended composition: - Page heading with a concise status
sentence. - First row: system health panel and benchmark comparison
panel. - Second row: large FPS / 1% low metric tiles and active
optimization profile. - Third row: quick actions and recent activity.

**System health panel** - CPU, GPU, RAM usage. - Temperature where
available. - Disk space or capture-storage status as optional. - Show
source and freshness of each reading.

**Benchmark panel** - Compare baseline and latest run. - Show average
FPS and 1% low separately. - Include resolution, graphics preset, run
date, and test conditions. - Provide a link to full report. - Never
imply that a preset guarantees a fixed FPS gain.

**Quick actions** - Run benchmark. - Review optimization
recommendations. - Open active loadout. - Open latest clip.

### 6.2 Desempenho

**Goal:** let users inspect, apply, and reverse performance changes
safely.

Include: - Benchmark history with selectable runs. - Before/after
comparison chart. - Preset cards such as Balanced, Competitive, and
Maximum Performance (names can change). - Detailed list of proposed
changes grouped by Windows, driver, and CS2. - Per-change explanation,
impact estimate, risk level, and rollback availability. - "Review
changes" step before applying. - Progress screen with cancellable
operations where safe. - Completion report and restore point / rollback
action.

**Critical UX:** never silently alter system settings. Explain
privileged operations, request consent, log changes, and provide a clear
undo route.

### 6.3 Loadouts

**Goal:** manage complete competitive setups as reusable profiles.

Use a profile library and a focused editor. Suggested categories: -
Mira - Viewmodel - Vídeo - HUD - Radar - Teclas

Capabilities: - Create, duplicate, rename, delete, pin, and compare
profiles. - Mark one profile as active. - Import/export using a
documented format. - Show unsaved changes. - Confirm before overwriting
an existing profile. - Offer "Apply in CS2" only when integration is
available.

### 6.4 Mira (crosshair editor)

**Goal:** provide direct manipulation and immediate preview.

Recommended layout: - Left: saved crosshair profiles and profile
actions. - Center: large preview canvas with background selector. -
Right: categorized controls. - Bottom: generated CS2 code, copy, import,
reset, save, and apply.

Controls: - Style/type. - Size, thickness, gap. - Outline and outline
opacity. - Color and opacity. - Center dot. - T-shape. - Dynamic
behavior / follow recoil, if supported by the game. - Preset
import/export.

Use sliders with numeric inputs for precision. Every control must update
the preview immediately. Provide keyboard and screen-reader labels.

### 6.5 Clips

**Goal:** make capture status, recent highlights, and editing clear.

Recommended composition: - Capture status card with
recording/replay-buffer state. - Storage and encoder status. - Recent
clips in a thumbnail grid/list. - Filters by map, date, duration, and
favorite. - Selected clip opens a dedicated editor workspace.

Editor workspace: - Large preview. - Timeline with draggable in/out
points. - Clip strip / scene segments. - Aspect ratio selector (16:9,
9:16, 1:1). - Trim, split, playback speed, and export. - Export presets
with resolution, frame rate, and destination. - Show estimated file size
and remaining disk space.

Do not imitate another product's timeline arrangement. Use a distinct
timeline hierarchy and original controls.

### 6.6 Esports

**Goal:** provide optional competitive context without distracting from
the utility.

Use separate tabs or sub-navigation for: - Partidas - Notícias -
Ranking - Times

Each item should show source, event/league, time zone, and freshness.
Clearly label live, upcoming, and completed matches. Support search and
favorites. If live data is unavailable, show a transparent unavailable
state rather than fabricated results.

### 6.7 Configurações

Sections: - Geral: language, theme, startup behavior. - Integrações:
Steam/CS2 connection and permissions. - Captura: encoder, replay
duration, storage location. - Privacidade: telemetry and data
controls. - Atalhos: configurable keyboard shortcuts. - Sobre: version,
changelog, diagnostics, support.

## 7. Interaction patterns

### Buttons

-   Primary: filled lime, one per major action area.
-   Secondary: dark surface with border.
-   Tertiary: text/icon action.
-   Destructive: red, with confirmation.

### Forms and controls

-   Every input has a visible label.
-   Sliders show exact values and allow keyboard adjustment.
-   Toggles explain what enabling them changes.
-   Disabled controls include a reason.
-   Unsaved edits trigger a clear save/discard prompt.

### Feedback

-   Toast for quick success/failure.
-   Inline validation for form errors.
-   Persistent status for long-running tasks.
-   Progress indicators must reflect real progress, not decorative
    animation.
-   Use confirmation dialogs for destructive or system-level actions.

### Empty, loading, and error states

Design these for every major module: - Empty: explain what belongs here
and provide one next action. - Loading: skeletons for content;
determinate progress for measurable tasks. - Error: plain-language
cause, recovery action, and diagnostic details where appropriate. -
Offline: retain cached local data and identify which features need
connectivity.

## 8. Accessibility and usability

-   Maintain WCAG AA contrast for text and controls.
-   Do not rely on color alone for status.
-   Minimum interactive target: 32 × 32 px; prefer 36--44 px.
-   Visible keyboard focus.
-   Logical tab order.
-   Tooltips for icon-only buttons.
-   Respect reduced-motion settings.
-   Charts must include labels or a textual summary.

## 9. Responsive behavior

Although desktop is primary: - At 1100--1250 px: reduce card columns and
allow content scrolling. - At 900--1100 px: collapse sidebar to icon
rail; keep labels in tooltips. - Below 900 px: stack dashboard cards and
convert editor side panels into tabs/drawers. - Never shrink numeric
values or primary controls to unreadable sizes.

## 10. Data and integration boundaries

The UI must separate presentation from integrations.

Define explicit service interfaces for: - System telemetry. - CS2
process detection. - Benchmark execution and results. - Optimization
plan/apply/rollback. - Game configuration read/write. - Clip capture,
library, and export. - Esports data provider.

For each integration, implement: - Loading, success, partial,
unavailable, and error states. - Permission and capability checks. -
Timeouts and cancellation where appropriate. - Structured logs for
diagnostics. - Safe fallback when a capability is missing.

Do not simulate successful system changes. Demo mode must be visibly
labeled and use synthetic sample data.

## 11. Suggested component inventory

-   `AppShell`
-   `TitleBar`
-   `SidebarNavigation`
-   `GameConnectionBadge`
-   `DeviceSelector`
-   `PageHeader`
-   `MetricCard`
-   `SystemHealthPanel`
-   `BenchmarkComparison`
-   `OptimizationPresetCard`
-   `ChangeReviewList`
-   `ProgressTaskPanel`
-   `ProfileList`
-   `CategoryTabs`
-   `CrosshairPreview`
-   `CrosshairControls`
-   `CodeImportField`
-   `ClipLibrary`
-   `ClipTimeline`
-   `ExportSettings`
-   `MatchCard`
-   `NewsListItem`
-   `RankingTable`
-   `SettingsSection`
-   `Toast`
-   `ConfirmDialog`
-   `EmptyState`
-   `ErrorState`

Components should be reusable and driven by typed data models. Avoid a
monolithic screen component.

## 12. Suggested implementation sequence

1.  Build the shell, design tokens, navigation, and window states.
2.  Implement dashboard with clearly marked sample data.
3.  Build crosshair editor with live local preview.
4.  Build loadout/profile management and import/export.
5.  Implement benchmark history and comparison views.
6.  Integrate system telemetry and CS2 detection.
7.  Implement safe optimization review/apply/rollback.
8.  Build clip library and editor.
9.  Add esports data views.
10. Complete accessibility, error states, and automated UI tests.

## 13. Acceptance criteria

The first design/implementation pass is acceptable when: - The app has a
coherent original identity and does not resemble a pixel recreation. -
Every navigation item opens a distinct, useful screen. - Dashboard cards
have a clear information hierarchy. - Crosshair controls update a
preview immediately. - Loadout changes can be saved, discarded, and
duplicated. - Benchmark charts distinguish baseline from current
measurements. - Optimization changes are reviewed before application and
have rollback semantics. - Clip editing has a clear
preview/timeline/export flow. - Empty, loading, offline, and error
states are designed. - All displayed sample values are labeled as demo
data. - Keyboard focus and readable contrast are present throughout.

## 14. Instructions to the implementing LLM

Before coding: 1. Read this document fully. 2. Produce a screen map and
component tree. 3. Propose the data models and integration interfaces.
4. Identify which capabilities can be implemented locally and which
require external services or elevated permissions. 5. Build the design
system before individual pages. 6. Use the supplied visual references
only as broad direction; create fresh compositions and original details.
7. Do not invent working integrations. Mark unavailable actions as
disabled or demo-only. 8. Keep the code modular, typed, testable, and
consistent.

**Deliverables expected from the implementation LLM:** - Screen map and
navigation flow. - Design tokens and reusable components. -
High-fidelity desktop screens for all primary modules. - Functional
local interactions for profile editing and crosshair preview. - Explicit
integration contracts for system/game operations. - A list of
assumptions, unsupported capabilities, and required permissions.
