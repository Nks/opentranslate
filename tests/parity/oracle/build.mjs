import {
  build,
} from 'esbuild'
import {
  mkdir,
} from 'node:fs/promises'
import {
  fileURLToPath,
} from 'node:url'
import {
  dirname, resolve,
} from 'node:path'

const scriptDir = dirname(fileURLToPath(import.meta.url))
const rootDir = resolve(scriptDir, '..', '..', '..')
const outDir = resolve(rootDir, 'tests/parity/oracle/dist')
const idsStubPath = resolve(rootDir, 'tests/parity/oracle/ids.ts')

await mkdir(outDir, {
  recursive: true,
})

const cryptoNamespace = 'oracle-crypto'

const cryptoIdsPlugin = {
  name: 'oracle-ids',
  setup(buildOptions) {
    buildOptions.onResolve({
      filter: /^node:crypto$/,
    }, (args) => {
      if (args.namespace === cryptoNamespace) {
        return {
          path: args.path,
          external: true,
        }
      }

      return {
        path: 'node:crypto',
        namespace: cryptoNamespace,
      }
    })

    buildOptions.onLoad({
      filter: /.*/,
      namespace: cryptoNamespace,
    }, () => ({
      contents: [
        'const realCrypto = require("node:crypto")',
        `const oracleIds = require(${JSON.stringify(idsStubPath)})`,
        'module.exports = Object.assign({}, realCrypto, {',
        '  randomUUID: oracleIds.randomUUID,',
        '})',
      ].join('\n'),
      loader: 'js',
      resolveDir: rootDir,
    }))
  },
}

const vaultEffectsPath = resolve(rootDir, 'tests/parity/oracle/vault-effects.ts')

const vaultEffectsPlugin = {
  name: 'oracle-vault',
  setup(buildOptions) {
    buildOptions.onResolve({
      filter: /^@electron\/services\/secrets\/vault$/,
    }, (args) => {
      if (args.importer === vaultEffectsPath) {
        return undefined
      }

      return {
        path: vaultEffectsPath,
      }
    })
  },
}

const uiohookStubPath = resolve(rootDir, 'tests/parity/oracle/uiohook-stub.ts')

const uiohookStubPlugin = {
  name: 'oracle-uiohook',
  setup(buildOptions) {
    buildOptions.onResolve({
      filter: /^uiohook-napi$/,
    }, () => ({
      path: uiohookStubPath,
    }))
  },
}

const oracleOptions = {
  bundle: true,
  platform: 'node',
  target: 'node24',
  sourcemap: true,
  minify: false,
  format: 'cjs',
  outExtension: {
    '.js': '.cjs',
  },
  external: ['better-sqlite3'],
  banner: {
    js: '/* eslint-disable */',
  },
  tsconfig: resolve(rootDir, 'tsconfig.json'),
  alias: {
    electron: resolve(rootDir, 'tests/parity/oracle/electron-stub.ts'),
    '@shared': resolve(rootDir, 'shared'),
    '@electron': resolve(rootDir, 'electron'),
  },
  plugins: [cryptoIdsPlugin, vaultEffectsPlugin, uiohookStubPlugin],
  logLevel: 'info',
}

await build({
  ...oracleOptions,
  entryPoints: [resolve(rootDir, 'tests/parity/oracle/entry.ts')],
  outfile: resolve(outDir, 'oracle.cjs'),
})

console.warn('[build-oracle] oracle.cjs written to tests/parity/oracle/dist/')
