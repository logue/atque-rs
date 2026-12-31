import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { parseEnv } from 'node:util';

/** Project root directory. */
const projectRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

/**
 * Read and parse app.env in the project root.
 *
 * @returns {Record<string, string>} Parsed application settings.
 */
const readAppConfig = () => parseEnv(readFileSync(path.join(projectRoot, 'app.env'), 'utf-8'));

/**
 * Write JSON file with stable formatting.
 *
 * @param {string} relativePath File path relative to project root.
 * @param {unknown} data JSON-serializable data.
 * @returns {void}
 */
const writeJson = (relativePath, data) => {
  const targetPath = path.join(projectRoot, relativePath);
  writeFileSync(targetPath, `${JSON.stringify(data, null, 2)}\n`, 'utf-8');
};

/**
 * Update the package version of both crates in their Cargo.toml.
 *
 * @param {string} version Version string.
 * @returns {void}
 */
const syncCargoVersion = version => {
  for (const crate of ['app-core', 'atque']) {
    const cargoPath = path.join(projectRoot, 'crates', crate, 'Cargo.toml');
    const current = readFileSync(cargoPath, 'utf-8');
    const updated = current.replace(/^version = ".*"/m, `version = "${version}"`);
    writeFileSync(cargoPath, updated, 'utf-8');
  }
};

/**
 * Synchronize app metadata from app.env into build/runtime config files.
 *
 * @returns {void}
 */
const main = () => {
  const env = readAppConfig();

  const version = env.VERSION ?? '0.0.0';
  const identifier = env.APP_IDENTIFIER ?? 'dev.logue.atque-rs';
  const appName = env.PUBLIC_APP_NAME ?? 'Atque-rs';
  const summary = env.APP_SUMMARY ?? 'Marathon / Aleph One scenario splitter and merger';
  const description = env.APP_DESCRIPTION ?? 'Split and merge Marathon / Aleph One scenarios';

  const frontendPackage = JSON.parse(
    readFileSync(path.join(projectRoot, 'app/ui/package.json'), 'utf-8')
  );
  frontendPackage.version = version;
  writeJson('app/ui/package.json', frontendPackage);

  const tauriConfig = JSON.parse(
    readFileSync(path.join(projectRoot, 'crates/app-core/tauri.conf.json'), 'utf-8')
  );
  tauriConfig.version = version;
  tauriConfig.identifier = identifier;
  tauriConfig.productName = appName;
  tauriConfig.mainBinaryName = appName;

  if (Array.isArray(tauriConfig?.app?.windows) && tauriConfig.app.windows.length > 0) {
    tauriConfig.app.windows[0].title = appName;
  }

  if (tauriConfig?.bundle) {
    tauriConfig.bundle.shortDescription = summary;
    tauriConfig.bundle.longDescription = description;
    if (typeof tauriConfig.bundle.publisher !== 'string' || !tauriConfig.bundle.publisher.trim()) {
      tauriConfig.bundle.publisher = env.AUTHOR_NAME ?? 'Your Name';
    }
    if (tauriConfig.bundle.macOS) {
      tauriConfig.bundle.macOS.bundleName = appName;
    }
  }

  writeJson('crates/app-core/tauri.conf.json', tauriConfig);

  syncCargoVersion(version);

  console.log('Synced app metadata from app.env');
  console.log(`- version: ${version}`);
  console.log(`- identifier: ${identifier}`);
  console.log(`- appName: ${appName}`);
};

main();
