// Messages between the page and a grinder worker.
//
//   page → worker   init {module, glue}   a compiled WebAssembly.Module and the URL of its glue
//                   start {kernel, index} (re)start grinding
//                   stop                  stop grinding, keep the module
//                   close                 free everything and end the worker
//   worker → page   ready {build, ms}     the module is instantiated
//                   started {setupMs, memory}
//                   slice {tried, ms, found}   every SLICE_MS while grinding
//                   fault {message}

export const SLICE_MS = 250;
