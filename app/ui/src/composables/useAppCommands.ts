import { invoke } from '@tauri-apps/api/core';

import { i18n } from '@/plugins/i18n';

/** Text encoding of a scenario. */
export type Encoding = 'shift-jis' | 'mac-roman' | 'utf-8';

/** How to store pictures in a scenario. */
export type PictureMode = 'legacy' | 'embed';

/** A note about data that needs attention. */
export interface Notice {
  /** Number of the level, or null for the whole scenario. */
  level: number | null;
  /** Name of the level. */
  levelName: string | null;
  /** Path in the level's folder, or in the scenario folder without a level. Null for the level as a whole. */
  file: string | null;
  /** What the user should know. */
  message: string;
}

/** What a split wrote. */
export interface SplitReport {
  /** Number of files. */
  count: number;
  /** Notes about data that needs attention. */
  warnings: Notice[];
}

/** A place in a terminal text file that needs attention. */
export interface Finding {
  /** Path in the scenario folder. */
  path: string;
  /** Line, counted from 1. */
  line: number;
  /** Column, counted from 1. */
  column: number;
  /** `error` if a merge fails. */
  severity: 'error' | 'warning';
  /** What is wrong, in the language of the UI. */
  message: string;
}

/** A scenario opened to edit its terminals. */
export interface OpenedScenario {
  /** Encoding of its text. */
  encoding: Encoding;
  /** Message about the encoding, or null. */
  warning: string | null;
  /** Its levels, in the order of the file. */
  levels: {
    /** Number of the level. */
    index: number;
    /** Name in the level selection. */
    name: string;
    /** Whether it has terminals. */
    hasTerminals: boolean;
  }[];
}

/** Terminals of a level as text. */
export interface LevelText {
  /** Text to edit. */
  text: string;
  /** Numbers of the terminals that lose something when they are edited. */
  incomplete: number[];
}

/** A group of a terminal, as the game shows it. */
export interface Group {
  /** Line of the text where it starts, counted from 1. */
  line: number;
  /** Number of the terminal. */
  terminal: number;
  /** Name of the type, such as `PICT`. */
  kind: string;
  /** Number after the name, or null. */
  argument: number | null;
  /** Place of the picture. */
  placement: 'left' | 'right' | 'center';
  /** Wrapped lines with parts of the same style. */
  lines: {
    text: string;
    bold: boolean;
    italic: boolean;
    underline: boolean;
    /** Number of the color. */
    color: number;
  }[][];
}

/** What a text shows, and its problems. */
export interface Preview {
  /** Problems, in the order of the lines. */
  findings: Finding[];
  /** Groups of all terminals, or null if the text has errors. */
  groups: Group[] | null;
}

/** A picture of a scenario. */
export interface Picture {
  /** Data URL of the image. */
  url: string;
  /** Width in pixels. */
  width: number;
  /** Height in pixels. */
  height: number;
  /** Whether the game draws it beyond its frame, which has half of the width. */
  cinemascope: boolean;
}

/** Sets of text colors for terminals. */
export type ColorScheme = 'marathon' | 'rubicon' | 'custom';

/** Text colors in the settings file. Each list has `$C0` to `$C7` as `#rrggbb`. */
export interface TerminalColors {
  /** Set in use. */
  scheme: ColorScheme;
  /** Colors of the user. */
  custom: string[];
}

/** Stored text colors and those to choose from. */
export interface LoadedColors extends TerminalColors {
  /** Colors of Marathon. */
  marathon: string[];
  /** Colors of Marathon RubiconX. */
  rubicon: string[];
  /** Why the settings file cannot be used, or null. */
  error: string | null;
}

/** What a merge wrote. */
export interface MergeReport {
  /** Size of the scenario file in bytes. */
  size: number;
  /** Notes about data that needs attention. */
  warnings: Notice[];
}

/**
 * Provides typed wrappers around Tauri application commands.
 *
 * @returns Command wrapper functions for app-level Tauri commands.
 */
export function useAppCommands() {
  /**
   * Splits a scenario file into a folder of editable files.
   *
   * @param scenario Path of the scenario file.
   * @param folder Path of the folder to write, which must be new or empty.
   * @param encoding Encoding of the text in the scenario, or null to detect it.
   * @returns What was written.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const splitScenario = async (
    scenario: string,
    folder: string,
    encoding: Encoding | null
  ): Promise<SplitReport> => {
    return await invoke<SplitReport>('split_scenario', {
      scenario,
      folder,
      encoding,
      locale: i18n.global.locale.value
    });
  };

  /**
   * Merges a folder into a scenario file. An existing file is replaced.
   *
   * @param folder Path of a folder made by a split.
   * @param scenario Path of the scenario file to write.
   * @param encoding Encoding for the text, or null for the one of the folder.
   * @param pictures How to store pictures, or null for the way of the folder.
   * @returns What was written.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const mergeScenario = async (
    folder: string,
    scenario: string,
    encoding: Encoding | null,
    pictures: PictureMode | null
  ): Promise<MergeReport> => {
    return await invoke<MergeReport>('merge_scenario', {
      folder,
      scenario,
      encoding,
      pictures,
      locale: i18n.global.locale.value
    });
  };

  /**
   * Fetches the current application version from the backend.
   *
   * @returns Application version string.
   */
  const getAppVersion = async (): Promise<string> => {
    return await invoke<string>('get_app_version');
  };

  /**
   * Checks the terminals of a folder. No files are changed.
   *
   * @param folder Path of a folder made by a split.
   * @returns The findings, in the order of the files and lines.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const lintTerminals = async (folder: string): Promise<Finding[]> => {
    return await invoke<Finding[]>('lint_terminals', { folder, locale: i18n.global.locale.value });
  };

  /**
   * Opens a scenario to edit its terminals, instead of the one opened before.
   *
   * @param scenario Path of the scenario file.
   * @param encoding Encoding of its text, or null to detect it.
   * @returns The levels and the encoding.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const openTerminals = async (
    scenario: string,
    encoding: Encoding | null
  ): Promise<OpenedScenario> => {
    return await invoke<OpenedScenario>('open_terminals', {
      scenario,
      encoding,
      locale: i18n.global.locale.value
    });
  };

  /**
   * Fetches the terminals of a level of the opened scenario.
   *
   * @param level Number of the level.
   * @returns The text to edit.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const readTerminals = async (level: number): Promise<LevelText> => {
    return await invoke<LevelText>('read_terminals', { level, locale: i18n.global.locale.value });
  };

  /**
   * Checks a text and fetches what it shows. Nothing is stored.
   *
   * @param text Terminals of a level.
   * @returns The groups and problems.
   * @throws The message of the backend, as a string.
   */
  const previewTerminals = async (text: string): Promise<Preview> => {
    return await invoke<Preview>('preview_terminals', { text, locale: i18n.global.locale.value });
  };

  /**
   * Fetches a picture of the opened scenario.
   *
   * @param id Number of the picture.
   * @returns The picture, or null if the scenario does not have it.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const terminalPicture = async (id: number): Promise<Picture | null> => {
    return await invoke<Picture | null>('terminal_picture', {
      id,
      locale: i18n.global.locale.value
    });
  };

  /**
   * Writes the opened scenario with new terminals. An existing file is replaced.
   *
   * @param scenario Path of the scenario file to write.
   * @param edits Text of every level that was edited since the scenario was opened.
   * @returns Size of the file in bytes.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const saveTerminals = async (
    scenario: string,
    edits: { level: number; text: string }[]
  ): Promise<number> => {
    return await invoke<number>('save_terminals', {
      scenario,
      edits,
      locale: i18n.global.locale.value
    });
  };

  /**
   * Fetches the text colors in the settings file.
   *
   * @returns The colors, or the default ones and an error.
   * @throws The message of the backend, as a string.
   */
  const loadTerminalColors = async (): Promise<LoadedColors> => {
    return await invoke<LoadedColors>('load_terminal_colors', { locale: i18n.global.locale.value });
  };

  /**
   * Stores the text colors in the settings file.
   *
   * @param colors Colors to store.
   * @returns A promise that resolves when the file is written.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const saveTerminalColors = async (colors: TerminalColors): Promise<void> => {
    await invoke('save_terminal_colors', { colors, locale: i18n.global.locale.value });
  };

  /**
   * Replaces the text colors that an MML file sets. Nothing is stored.
   *
   * @param path Path of the MML file.
   * @param colors Colors for those that the file does not set.
   * @returns The new colors, or null if the file sets none.
   * @throws The message of the backend in the language of the UI, as a string.
   */
  const importTerminalColors = async (path: string, colors: string[]): Promise<string[] | null> => {
    return await invoke<string[] | null>('import_terminal_colors', {
      path,
      colors,
      locale: i18n.global.locale.value
    });
  };

  return {
    getAppVersion,
    importTerminalColors,
    lintTerminals,
    loadTerminalColors,
    mergeScenario,
    openTerminals,
    previewTerminals,
    readTerminals,
    saveTerminalColors,
    saveTerminals,
    splitScenario,
    terminalPicture
  };
}
