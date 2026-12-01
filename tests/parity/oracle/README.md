# Oracle harness notes

## Egress gate

`installNetworkRewrite()` (from `network-rewrite.ts`) is the only path out of the
oracle process. It gates global `fetch`, `http.request` / `http.get`,
`https.request` / `https.get`, `net.connect` / `net.createConnection`,
`tls.connect`, `http2.connect`, and the undici module entries `request`,
`stream`, `pipeline`, `connect`, `fetch`. Anything that does not target the fake
provider's origin fails at once with
`oracle: outbound request blocked: <host>`.

Google hosts (`translation.googleapis.com`, `oauth2.googleapis.com`) are rewritten
to the fake origin at the request layer (`fetch`, `http.request` / `http.get`,
undici entries). At the socket layer (`net`, `tls`, `http2`) Google is not the
fake and is therefore blocked; nothing legitimate opens a raw socket to it.

## Parity headers and log entries

Requests the oracle sends carry `x-parity-call: <id>` (from the active call
context) and `x-parity-host: <host>` (the originally requested host, before any
Google rewrite). The fake records `call` and `host` from them, keeps both out of
the logged `headers`, and logs `host` on every entry. Requests sent to the fake
directly (LibreTranslate) carry `x-parity-host` with the fake's own host, which
`normalizeTranscriptLine` replaces with `<fake>`. A rewritten
Google request keeps its real Google host in the entry, so a wrong Google host
with the right path cannot compare equal.

For `POST /token` the fake verifies the RS256 `assertion=` form pair against the
public key carried by the routes post (`jwt_public_key`, sent when the `fake`
line carries one, or registered late through `/__jwt_key` by the
`service_account` line) and logs `sig_ok: true|false` on the entry. Without a
key it logs `sig_ok: null`. Normalization masks the signature segment of the
assertion but leaves `sig_ok` untouched, so a wrong or empty signature surfaces
as `sig_ok: false` instead of comparing equal.

## Service-account line and the `<data>` token

`{"t":"service_account","name":"<file>.json","client_email":"<email>"}`
generates an RSA key pair at run time (`node:crypto`), writes a Google
service-account credentials JSON (private key + given email) under that name
into the data directory, and registers the public key with the fake. The key
pair is never committed and never written outside the run's data directory
(which `removeUserDataDirectory` deletes on exit). Registration is immediate
when the fake already runs (POST `/__jwt_key`); when it does not, the oracle
keeps the public key and sends it with the next `/__routes` post.

A case line containing `<data>` has it replaced with the run's data directory
before the line is parsed (mirroring the `<data>` normalization placeholder),
so a case can point `credentialsJsonPath` at a file the `service_account` line
wrote: `"credentialsJsonPath":"<data>/parity-sa.json"`.

## Reset routes

A fake route may answer `{"reset":true}` instead of a status: the fake logs the
request and destroys the connection before any response, which both sides see
as a network failure. Use it for unreachable endpoints; the egress gate's
block text is oracle-only and cannot be ported to the core.

## Attribution strictness

Every logged entry must carry `x-parity-call` and must target a call that can
still be drained. An entry without the header, or one whose call has already
finished, fails the next drain with `oracle: unattributed http entry: <METHOD>
<path>`. Entries buffered for a call that never drained (a started call dropped
by `resetCalls`) fail that next drain or the reset itself.

## Provider HTTP kernel under the oracle

The harness providers pass `fetchImpl: rewrittenFetch` into the kernel
(`electron/services/http/provider-http.ts`). Consequences to know when reading
transcripts:

- Setting `fetchImpl` drops the kernel's dispatcher: the `config.dispatcher`
  branch is never taken, so `allowSelfSignedTls` has no effect in the oracle.
  This is fine here: the fake provider is plain HTTP.
- Request headers are rebuilt as a plain record before being passed on, so
  duplicate header names collapse (last value wins).
- Google's token flow (google-auth-library over node-fetch) lands on the
  rewritten `http.request` path, where `plainRequestOptions` keeps only
  protocol, host, port, path, method and headers: `agent` and `timeout` options
  are dropped. The oracle pins the clock and the routes are instant, so neither
  affects transcripts.
