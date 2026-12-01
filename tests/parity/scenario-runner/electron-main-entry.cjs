'use strict'

const net = require('node:net')
const tls = require('node:tls')

const googleHost = 'translation.googleapis.com'

function readFakeOrigin() {
  const raw = process.env.OPENTRANSLATE_FAKE_ORIGIN

  if (typeof raw !== 'string' || raw.length === 0 || !URL.canParse(raw)) {
    return null
  }

  const url = new URL(raw)

  if (url.protocol !== 'http:' && url.protocol !== 'https:') {
    return null
  }

  return url
}

function hostOfConnectOptions(options) {
  if (typeof options !== 'object' || options === null) {
    return null
  }

  if (options.host === googleHost) {
    return 'google'
  }

  if (typeof options.hostname === 'string' && options.hostname === googleHost) {
    return 'google'
  }

  return null
}

function splitCallback(args) {
  const last = args[args.length - 1]

  if (typeof last === 'function') {
    return {
      options: args[args.length - 2],
      callback: last,
    }
  }

  return {
    options: args[0],
    callback: null,
  }
}

function installGoogleOriginRedirect(fakeOrigin) {
  const realTlsConnect = tls.connect

  tls.connect = function connectWithFakeGoogle(...args) {
    const {
      options, callback,
    } = splitCallback(args)

    if (hostOfConnectOptions(options) !== 'google') {
      return realTlsConnect(...args)
    }

    const redirected = {
      ...options,
      host: fakeOrigin.hostname,
      port: Number(fakeOrigin.port),
    }

    delete redirected.servername
    delete redirected.hostname
    delete redirected.session
    delete redirected.ALPNProtocols
    delete redirected.rejectUnauthorized
    delete redirected.ca
    delete redirected.cert
    delete redirected.key

    const socket = net.connect(redirected)
    socket.once('connect', () => socket.emit('secureConnect'))

    if (callback !== null) {
      socket.once('secureConnect', () => callback(null, socket))
    }

    return socket
  }
}

const fakeOrigin = readFakeOrigin()

if (fakeOrigin !== null) {
  installGoogleOriginRedirect(fakeOrigin)
}

const appArguments = process.argv.slice(1)
const mainEntry = appArguments.find((arg) => arg.endsWith('main.cjs'))

if (mainEntry === undefined) {
  process.stderr.write('scenario-runner: no main.cjs argument after the entry wrapper\n')
  process.exit(1)
}

require(mainEntry)
