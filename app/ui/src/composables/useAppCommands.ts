import { invoke } from '@tauri-apps/api/core';

import { i18n } from '@/plugins/i18n';

/** Text encoding of a scenario. */
export type Encoding = 'shift-jis' | 'mac-roman' | 'utf-8';

/** How to store pictures in a scenario. */
export type PictureMode = 'legacy' | 'embed';

/** What a split wrote. */
export interface SplitReport {
  /** Number of files. */
  count: number;
  /** Messages about data that needs attention. */
  warnings: string[];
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

/** What a merge wrote. */
export interface MergeReport {
  /** Size of the scenario file in bytes. */
  size: number;
  /** Messages about data that needs attention. */
  warnings: string[];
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

  return {
    getAppVersion,
    lintTerminals,
    mergeScenario,
    splitScenario
  };
}
