// SPDX-FileCopyrightText: 2026 David Moore
// SPDX-License-Identifier: GPL-3.0-or-later

// Runs Calvin away from the page, so that the page stays responsive.
//
// Calvin is an ordinary program that reads a request and writes an answer
// (`crates/calvin-web`). Programs like that ask for what they need through
// WASI, a small standard set of functions; this provides the few Calvin uses.
// It has no files, no network and no way to reach the page.

const SUCCESS = 0;
const BAD_FILE = 8;
const NOT_SUPPORTED = 58;
const [INPUT, OUTPUT, ERRORS] = [0, 1, 2];

/** Thrown to leave a program that says it is done. */
class Exit {
  constructor(code) {
    this.code = code;
  }
}

/** Runs the program once, passing on each line that it writes. */
export function run(module, request, tell) {
  const input = new TextEncoder().encode(request);
  const written = { [OUTPUT]: "", [ERRORS]: "" };
  const decoders = { [OUTPUT]: new TextDecoder(), [ERRORS]: new TextDecoder() };
  let consumed = 0;
  let memory;
  const view = () => new DataView(memory.buffer);

  /** The pieces of memory that a read or write is about. */
  const pieces = (list, count) =>
    Array.from({ length: count }, (_, index) => {
      const at = list + 8 * index;
      const [start, length] = [view().getUint32(at, true), view().getUint32(at + 4, true)];
      return new Uint8Array(memory.buffer, start, length);
    });

  const nothing = (count, size) => {
    view().setUint32(count, 0, true);
    view().setUint32(size, 0, true);
    return SUCCESS;
  };

  const provided = {
    args_sizes_get: nothing,
    args_get: () => SUCCESS,
    environ_sizes_get: nothing,
    environ_get: () => SUCCESS,
    clock_time_get(clock, _precision, result) {
      const now = clock === 0 ? Date.now() : performance.now();
      view().setBigUint64(result, BigInt(Math.round(now * 1e6)), true);
      return SUCCESS;
    },
    fd_read(file, list, count, result) {
      if (file !== INPUT) return BAD_FILE;
      let total = 0;
      for (const piece of pieces(list, count)) {
        const part = input.subarray(consumed, consumed + piece.length);
        piece.set(part);
        consumed += part.length;
        total += part.length;
      }
      view().setUint32(result, total, true);
      return SUCCESS;
    },
    fd_write(file, list, count, result) {
      if (!(file in written)) return BAD_FILE;
      let total = 0;
      for (const piece of pieces(list, count)) {
        written[file] += decoders[file].decode(piece, { stream: true });
        total += piece.length;
      }
      view().setUint32(result, total, true);
      const lines = written[file].split("\n");
      written[file] = lines.pop();
      for (const line of lines) {
        if (file === OUTPUT) tell(line);
        else console.error(line);
      }
      return SUCCESS;
    },
    fd_prestat_get: () => BAD_FILE,
    proc_exit(code) {
      throw new Exit(code);
    },
  };

  const functions = {};
  for (const { name } of WebAssembly.Module.imports(module)) {
    functions[name] = provided[name] ?? (() => NOT_SUPPORTED);
  }
  const instance = new WebAssembly.Instance(module, { wasi_snapshot_preview1: functions });
  memory = instance.exports.memory;
  try {
    instance.exports._start();
  } catch (reason) {
    if (!(reason instanceof Exit)) throw reason;
    if (reason.code !== 0) throw new Error(`Calvin stopped with code ${reason.code}`);
  }
}

if (typeof WorkerGlobalScope !== "undefined") {
  let module;
  self.onmessage = ({ data }) => {
    if (data.module) {
      module = data.module;
      return;
    }
    run(module, data.request, (line) => self.postMessage({ line }));
    self.postMessage({ done: true });
  };
}
