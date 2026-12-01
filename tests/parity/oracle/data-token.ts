import { userDataDirectory } from './electron-stub'

const DATA_DIR_TOKEN: string = '<data>'

function escapedDataDirectory(): string {
  return JSON.stringify(userDataDirectory()).slice(1, -1)
}

export function dataTokenExpanded(line: string): string {
  return line.split(DATA_DIR_TOKEN).join(escapedDataDirectory())
}
