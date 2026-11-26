// Messages between the page and a grinder worker.
//
//   page → worker   init {module, glue}      a compiled WebAssembly.Module and the URL of its glue
//                   start {kind, deployer?}  a new engine for G, or for C salts of `deployer`
//                   hunts {hunts}            replace the hunts: [{id, prefix, suffix}]
//                   stop                     stop grinding, keep the engine and its finds
//                   forget {handle}          drop a find and its secret
//                   sell {id, method, args}  sellAccount / sellContract on a find; answered by id
//                   close                    free everything and end the worker
//   worker → page   ready {build, ms}        the module is instantiated
//                   slice {tried, ms, finds} every SLICE_MS while grinding
//                   {id, value | error}      the answer to a request
//                   fault {message}

export const SLICE_MS = 250;
