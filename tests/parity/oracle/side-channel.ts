function writeSideLine(line: string): void {
  process.stderr.write(`${line}\n`)
}

export function announceDataDir(path: string): void {
  writeSideLine(JSON.stringify({
    t: 'data_dir',
    path,
  }))
}

export function announceFakeOrigin(origin: string): void {
  writeSideLine(JSON.stringify({
    t: 'fake_origin',
    origin,
  }))
}
