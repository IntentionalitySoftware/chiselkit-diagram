// Host wrapper for the chiselkit-diagram WebAssembly module. Works anywhere
// WebAssembly does; it touches no DOM, network, clock or storage.

const encoder = new TextEncoder()
const decoder = new TextDecoder()

/** @param {WebAssembly.Module} module */
export function open(module) {
  let api = null
  const raw = (request) => {
    try {
      api ??= new WebAssembly.Instance(module, {}).exports
      const bytes = encoder.encode(JSON.stringify(request))
      const at = api.ck_alloc(bytes.length) >>> 0
      new Uint8Array(api.memory.buffer, at, bytes.length).set(bytes)
      const length = api.ck_run() >>> 0
      const out = new Uint8Array(api.memory.buffer, api.ck_out_ptr() >>> 0, length)
      return decoder.decode(out)
    } catch (error) {
      if (!(error instanceof WebAssembly.RuntimeError)) throw error
      // A trapped instance cannot be trusted again. Documents live with the caller.
      api = null
      return '{"ok":false,"code":"EngineUnavailable","message":"the engine stopped; it is safe to retry"}'
    }
  }
  const call = (request) => JSON.parse(raw(request))
  return {
    raw,
    create: (graph, scene) => call({ op: "create", graph, scene }),
    verify: (document) => call({ op: "verify", document }),
    preview: (document, edits, baseTx) => call({ op: "preview", document, edits, baseTx }),
    apply: (document, edits, baseTx) => call({ op: "apply", document, edits, baseTx }),
    undo: (document, changes, baseTx) => call({ op: "undo", document, changes, baseTx }),
    replay: (document, changes) => call({ op: "replay", document, changes }),
    relayout: (document, baseTx) => call({ op: "relayout", document, baseTx }),
    memory: () => api?.memory.buffer.byteLength ?? 0,
  }
}
