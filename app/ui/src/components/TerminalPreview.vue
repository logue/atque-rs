<script setup lang="ts">
/** Shows a group of a terminal like the game. */
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';

import ChevronLeft16 from '@carbon/icons/es/chevron--left/16.js';
import ChevronRight16 from '@carbon/icons/es/chevron--right/16.js';

import type { Encoding, Group, Picture } from '@/composables/useAppCommands';

/** Part of the screen, in pixels of the game. */
interface Area {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Areas for text and pictures on the screen of 640 × 320 pixels. */
const FULL: Area = { x: 72, y: 27, width: 496, height: 266 };
const LEFT: Area = { x: 9, y: 27, width: 307, height: 266 };
const RIGHT: Area = { x: 324, y: 27, width: 307, height: 266 };
const WIDE: Area = { x: 9, y: 27, width: 622, height: 266 };

/** Width of pictures that are made to cover the whole terminal. */
const CINEMASCOPE = 614;

/** Number of lines on a page. */
const PAGE = 22;
/** Height of a line. */
const LINE_HEIGHT = 12;

const { group, encoding, colors, picture } = defineProps<{
  /** The group to show. */
  group: Group;
  /** Encoding of the scenario, which decides the font of the game. */
  encoding: Encoding;
  /** Colors of the text by their number in `$C`. */
  colors: string[];
  /** Picture of the group, or null if there is none to show. */
  picture: Picture | null;
  /** Why the picture is not shown, or an empty string. */
  pictureError: string;
}>();

const { t } = useI18n();

/** Page of the text, counted from 0 */
const page = ref(0);

/** Number of pages */
const pages = computed(() => Math.max(1, Math.ceil(group.lines.length / PAGE)));

watch(
  () => [group.terminal, group.line],
  () => (page.value = 0)
);
watch(pages, count => (page.value = Math.min(page.value, count - 1)));

/** Whether the group has a picture above a single line of text */
const isLogon = computed(() => group.kind === 'LOGON' || group.kind === 'LOGOFF');

/** Where the picture or the map goes, or null without one */
const pictureArea = computed(() => {
  if (isLogon.value) return WIDE;
  if (group.kind !== 'PICT' && group.kind !== 'CHECKPOINT') return null;
  return { left: LEFT, right: RIGHT, center: WIDE }[group.placement];
});

/** Whether there is a preview for this type of group */
const isShown = computed(() => pictureArea.value !== null || group.kind === 'INFORMATION');

/**
 * Whether the picture covers the whole terminal, with the text on top. The game
 * only does this if the frame in the picture is narrower than its pixels.
 */
const isWide = computed(
  () =>
    pictureArea.value !== null &&
    pictureArea.value.width < CINEMASCOPE &&
    picture?.width === CINEMASCOPE &&
    // Saving cannot give these a frame.
    !picture.url.startsWith('data:image/jpeg')
);

/** Where the image goes: centered, and made smaller if it does not fit */
const image = computed<Area | null>(() => {
  const area = pictureArea.value;
  if (!area || !picture) return null;
  // The game places the narrow frame, and draws the image beyond it. The preview
  // does so without that frame, too, because saving adds it.
  const frame = picture.cinemascope || isWide.value ? picture.width / 2 : picture.width;
  const scale = Math.min(1, area.width / frame, area.height / picture.height);
  const height = picture.height * scale;
  return {
    x: area.x + (area.width - frame * scale) / 2,
    y: area.y + (area.height - height) / 2,
    width: picture.width * scale,
    height
  };
});

/**
 * Returns the width of a character in the font of the game.
 *
 * @param character The character.
 * @returns Width in pixels at 12 points.
 */
const widthOf = (character: string) => {
  if (encoding === 'mac-roman') return 7;
  // ASCII and half-width katakana.
  return /[\u0020-\u007E\uFF61-\uFF9F]/.test(character) ? 8 : 12;
};

/** Runs of the page with the position of each character */
const runs = computed(() => {
  const area = isLogon.value ? WIDE : group.kind === 'INFORMATION' ? FULL : null;
  const start = area ?? (group.placement === 'right' ? LEFT : RIGHT);
  if (!isShown.value || (group.placement === 'center' && !isLogon.value)) return [];
  let top = start.y;
  if (isLogon.value && image.value) top = image.value.y + image.value.height;

  const first = page.value * PAGE;
  return group.lines.slice(first, first + PAGE).flatMap((line, row) => {
    const length = line
      .flatMap(run => [...run.text])
      .reduce((sum, character) => sum + widthOf(character), 0);
    let x = isLogon.value ? start.x + (start.width - length) / 2 : start.x;
    return line.map(run => {
      const positions: number[] = [];
      for (const character of run.text) {
        // SVG counts UTF-16 units.
        for (let unit = 0; unit < character.length; unit++) positions.push(x);
        x += widthOf(character);
      }
      return {
        ...run,
        x: positions.join(' '),
        y: top + (row + 1) * LINE_HEIGHT - 2,
        fill: colors[run.color] ?? colors[0]
      };
    });
  });
});

/** Text instead of the picture, or an empty string */
const placeholder = computed(() => {
  if (group.kind === 'CHECKPOINT') return t('map', { number: group.argument });
  return picture ? '' : t('no_picture', { number: group.argument });
});
</script>

<template>
  <figure class="preview">
    <svg viewBox="0 0 640 320" role="img" :aria-label="t('preview')">
      <rect width="640" height="320" fill="#000" />
      <rect width="640" height="18" fill="#270000" />
      <rect y="302" width="640" height="18" fill="#270000" />
      <image
        v-if="image && picture"
        :x="image.x"
        :y="image.y"
        :width="image.width"
        :height="image.height"
        :href="picture.url"
      />
      <g v-else-if="pictureArea" class="placeholder">
        <rect v-bind="pictureArea" />
        <text
          :x="pictureArea.x + pictureArea.width / 2"
          :y="pictureArea.y + pictureArea.height / 2"
        >
          {{ placeholder }}
        </text>
      </g>
      <text v-if="!isShown" class="note" x="320" y="164">{{ t('not_shown') }}</text>
      <text
        v-for="(run, index) in runs"
        :key="index"
        class="run"
        :class="{ english: encoding === 'mac-roman' }"
        :x="run.x"
        :y="run.y"
        :fill="run.fill"
        :font-weight="run.bold ? 'bold' : undefined"
        :font-style="run.italic ? 'italic' : undefined"
        :text-decoration="run.underline ? 'underline' : undefined"
      >
        {{ run.text }}
      </text>
    </svg>
    <figcaption>
      <span>
        {{ t('group', { terminal: group.terminal, group: `#${group.kind}` }) }}
        {{ group.argument ?? '' }}
      </span>
      <span v-if="pages > 1" class="pages">
        <cds-icon-button kind="ghost" size="sm" :disabled.prop="page === 0" @click="page--">
          <cds-icon slot="icon" :icon.prop="ChevronLeft16" />
          <span slot="tooltip-content">{{ t('previous') }}</span>
        </cds-icon-button>
        {{ t('page', { page: page + 1, pages }) }}
        <cds-icon-button kind="ghost" size="sm" :disabled.prop="page + 1 >= pages" @click="page++">
          <cds-icon slot="icon" :icon.prop="ChevronRight16" />
          <span slot="tooltip-content">{{ t('next') }}</span>
        </cds-icon-button>
      </span>
    </figcaption>
    <p v-if="isWide && !picture?.cinemascope" class="note-below">
      {{ t('lost_frame', { number: group.argument }) }}
    </p>
    <p v-if="pictureError" class="error">{{ pictureError }}</p>
  </figure>
</template>

<i18n lang="yaml">
en:
  preview: Preview of the terminal
  group: 'Terminal {terminal}: {group}'
  page: 'Page {page} of {pages}'
  previous: Previous page
  next: Next page
  map: 'Map with goal {number}'
  no_picture: 'No picture {number} in this scenario'
  not_shown: There is no preview for this group.
  lost_frame: 'Picture {number} has no Cinemascope frame, and Aleph One shows it smaller. Saving adds the frame.'
ja:
  preview: ターミナルのプレビュー
  group: 'ターミナル{terminal}：{group}'
  page: '{pages}ページ中{page}ページ目'
  previous: 前のページ
  next: 次のページ
  map: '目標{number}の地図'
  no_picture: 'このシナリオに画像{number}はありません'
  not_shown: このグループのプレビューはありません。
  lost_frame: '画像{number}にはCinemascope用の枠がないため、Aleph Oneでは小さく表示されます。保存すると枠が付きます。'
</i18n>

<style lang="scss" scoped>
@use 'sass:list';
@use '@carbon/styles/scss/spacing' as *;
@use '@carbon/styles/scss/type';

svg {
  display: block;
  inline-size: 100%;
}

// The fonts of Aleph One JP: Source Han Mono with the characters of Shift_JIS,
// and with slanted Japanese characters, which no font has by itself. They are
// only for the screen of the game. OFL.txt next to them is their license.
$terminal-fonts: (
  'Regular': (
    400,
    normal
  ),
  'RegularIt': (
    400,
    italic
  ),
  'Bold': (
    700,
    normal
  ),
  'BoldIt': (
    700,
    italic
  )
);

@each $name, $style in $terminal-fonts {
  @font-face {
    font-family: 'AlephJP Terminal Mono';
    font-weight: list.nth($style, 1);
    font-style: list.nth($style, 2);
    font-display: swap;
    src: url('@/assets/fonts/AlephJPTerminalMono-#{$name}.woff2') format('woff2');
  }
}

// The colors of the screen are those of the game, not of the theme.
.run {
  // Not the `font` shorthand, which would reset the bold and italic attributes.
  font-family: 'AlephJP Terminal Mono', 'IBM Plex Mono', 'IBM Plex Sans JP', monospace;
  font-size: 12px;
  white-space: pre;

  // English scenarios are shown with the font of the English version.
  &.english {
    font-family: 'Courier Prime', 'IBM Plex Mono', monospace;
  }
}

.placeholder {
  rect {
    fill: none;
    stroke: #009c00;
    stroke-dasharray: 4;
  }
}

.placeholder text,
.note {
  font-size: 12px;
  text-anchor: middle;
  fill: #009c00;
}

.note-below {
  @include type.type-style('label-01');

  color: var(--cds-text-secondary);
}

figcaption {
  @include type.type-style('label-01');

  display: flex;
  align-items: center;
  justify-content: space-between;
  min-block-size: $spacing-07;
  color: var(--cds-text-secondary);
}

.pages {
  display: flex;
  gap: $spacing-02;
  align-items: center;
}

.error {
  @include type.type-style('label-01');

  color: var(--cds-text-error);
}
</style>
