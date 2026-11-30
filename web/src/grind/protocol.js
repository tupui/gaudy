// Messages between the page and a grinder worker.
//
//   page → worker   init {module, glue}      a compiled WebAssembly.Module and the URL of its glue
//                   start {kind, deployer?, epoch, gpu?}  a new engine for G, or for C salts of
//                                            `deployer`; `gpu` grinds G on the GPU instead
//                   hunts {hunts}            replace the hunts: [{id, prefix, suffix}]
//                   stop                     stop grinding, keep the engine and its finds
//                   forget {handle}          drop a find and its secret
//                   sell {id, method, args}  sellAccount / sellContract on a find; answered by id
//   worker → page   ready {build, ms}        the module is instantiated
//                   slice {epoch, tried, ms, finds} every SLICE_MS while grinding
//                   {id, value | error}      the answer to a request; `error` is {name, message}
//                   gpu {on, why?}           the GPU grinds, or does not, and why
//                   fault {message}          the worker is broken, and its finds may be

export const SLICE_MS = 250;
